//! Pipes and ducts in Properties: the system, the pipe type (a series from
//! PilonDesigner's catalogue offered for the system's medium), its size,
//! insulation and the heights of its ends.

use creabim_core::mep::{systems, Pipe, SystemKind};
use creabim_services::pipe_types::{self, Medium, PipeType};
use eframe::egui;

/// The medium a system's pipes carry: which types it offers.
pub fn medium(kind: SystemKind) -> Medium {
    match kind {
        SystemKind::ColdWater | SystemKind::HotWater | SystemKind::Circulation => Medium::Voda,
        SystemKind::Sanitary | SystemKind::Storm => Medium::Kanal,
        SystemKind::FireWater => Medium::Poziar,
        SystemKind::Gas => Medium::Plyn,
        SystemKind::HeatingSupply | SystemKind::HeatingReturn => Medium::Ukur,
        SystemKind::CoolingSupply | SystemKind::CoolingReturn => Medium::Chlad,
        SystemKind::MedGas => Medium::Medplyn,
        SystemKind::Flue => Medium::Dym,
        SystemKind::AirSupply | SystemKind::AirExhaust => Medium::Vzt,
        SystemKind::Refrigerant => Medium::Chladivo,
        SystemKind::Other => Medium::Voda,
    }
}

/// Give `p` the size of `t` nearest `nominal_mm`, its diameters with it.
pub fn set_size(p: &mut Pipe, t: &PipeType, nominal_mm: f64) {
    if let Some(s) = t.size(nominal_mm) {
        p.pipe_type = t.id.clone();
        p.nominal_mm = s.nominal_mm;
        p.outer_mm = s.outer_mm;
        p.inner_mm = s.inner_mm;
        p.height_mm = match t.shape {
            // a height made with this width (the series of the duct sizing)
            Some(pipe_types::DuctShape::Rect) => {
                let want = p.height_mm.unwrap_or(s.nominal_mm / 2.0);
                Some(creabim_services::ductsizing::rect_height(s.nominal_mm, want).unwrap_or(want))
            }
            _ => None,
        };
    }
}

/// Change `p`'s type to `t`, keeping its outside diameter as near as the
/// series allows, as a run that changes material.
pub fn set_type(p: &mut Pipe, t: &PipeType) {
    let outer = p.outer_mm;
    if let Some(s) = t.closest_outer(outer) {
        let nominal = s.nominal_mm;
        set_size(p, t, nominal);
    }
}

/// A size's label: "16x2", "DN 15 (21,3)".
pub fn size_label(p: &Pipe) -> String {
    match pipe_types::by_id(&p.pipe_type) {
        Some(t) => t.size_label(p.nominal_mm, p.height_mm),
        None => format!("{:.0}", p.nominal_mm),
    }
}

/// The name a pipe is given when drawn: its system and size, "K 50x3".
pub fn auto_name(p: &Pipe) -> String {
    format!("{} {}", p.system, size_label(p))
}

/// Is `name` one the program gave a pipe of `p`'s system (its system and
/// a size of any type), not one typed by hand?
fn auto_named(p: &Pipe, name: &str) -> bool {
    let Some(rest) = name.strip_prefix(&format!("{} ", p.system)) else {
        return false;
    };
    pipe_types::all().iter().any(|t| {
        t.sizes
            .iter()
            .any(|s| t.size_label(s.nominal_mm, p.height_mm) == rest)
    })
}

/// A pipe's name follows its size and type when they change, as long as
/// it is the one the program gave it (George 2026-12-12: a D50 drop drawn
/// as KG 110 and changed to AS+ 50 stayed "K DN 100 (110)", and the drain
/// calculation named it so).
pub fn rename_settle(model: &creabim_core::Model, tx: &Transaction) -> Transaction {
    let mut out = Transaction::new("names");
    for op in &tx.ops {
        let creabim_core::Op::Replace { before, after } = op else {
            continue;
        };
        let (ElementKind::Pipe(a), ElementKind::Pipe(b)) = (&before.kind, &after.kind) else {
            continue;
        };
        if after.name != before.name || !auto_named(a, &before.name) {
            continue;
        }
        let name = auto_name(b);
        if name == after.name {
            continue;
        }
        let Some(now) = model.get(after.id) else {
            continue;
        };
        let mut renamed = now.clone();
        renamed.name = name;
        out = out.replace(now.clone(), renamed);
    }
    out
}

/// The pipes whose program-given name no longer says their size or type
/// (a file saved before names followed them): named anew.
pub fn stale_names(model: &creabim_core::Model) -> Transaction {
    let mut out = Transaction::new("names");
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let name = auto_name(p);
        if e.name != name && auto_named(p, &e.name) {
            let mut renamed = e.clone();
            renamed.name = name;
            out = out.replace(e.clone(), renamed);
        }
    }
    out
}

/// A length field in a row, as the rest of Properties draws them.
fn num(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

/// "Add valve or accessory" under a pipe's fields: the kinds its medium
/// takes; the one picked.
pub fn valve_add(ui: &mut egui::Ui, p: &Pipe) -> Option<&'static str> {
    let kinds = creabim_core::mep::valves_for(p.kind());
    if kinds.is_empty() {
        return None;
    }
    let mut picked = None;
    let width = ui.available_width().min(220.0);
    crate::app::helpui::combo(ui, "Add valve")
        .selected_text(crate::i18n::tr("Valve or accessory…"))
        .width(width)
        .show_ui(ui, |ui| {
            for k in kinds {
                let r = ui.selectable_label(false, crate::i18n::tr(k.name));
                let r = if k.norm.is_empty() {
                    r
                } else {
                    r.on_hover_text(k.norm)
                };
                if r.clicked() {
                    picked = Some(k.code);
                }
            }
        });
    picked
}

/// Where a new valve goes on the pipe `id`: its middle, or the widest
/// free stretch between the valves already on it.
pub fn valve_place(model: &creabim_core::Model, id: creabim_core::ElementId) -> f64 {
    let mut ts: Vec<f64> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(v) if v.pipe == id => Some(v.t),
            _ => None,
        })
        .collect();
    ts.extend([0.0, 1.0]);
    ts.sort_by(f64::total_cmp);
    ts.windows(2)
        .max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))
        .map_or(0.5, |w| (w[0] + w[1]) / 2.0)
}

/// A valve's fields; the name of the change, or "" for none.
pub fn valve_fields(
    ui: &mut egui::Ui,
    model: &creabim_core::Model,
    v: &mut creabim_core::mep::Valve,
) -> &'static str {
    let mut label = "";
    let Some(pipe) = v.host(model) else {
        return label;
    };
    let width = ui.available_width().min(220.0);
    let this = v.kind_def();
    crate::app::helpui::combo(ui, "Kind")
        .selected_text(this.map_or(v.kind.clone(), |k| crate::i18n::tr(k.name)))
        .width(width)
        .show_ui(ui, |ui| {
            for k in creabim_core::mep::valves_for(pipe.kind()) {
                if ui
                    .selectable_label(v.kind == k.code, crate::i18n::tr(k.name))
                    .clicked()
                    && v.kind != k.code
                {
                    v.kind = k.code.into();
                    label = "Valve kind";
                }
            }
        });
    // along the pipe, from its start
    let len = pipe.start.distance(pipe.end);
    let mut at = v.t * len;
    if len > 1e-6 && num(ui, "From the pipe's start", &mut at, 0.0, len) {
        v.t = (at / len).clamp(0.0, 1.0);
        label = "Move valve";
    }
    if v.kind == "vpust" {
        // a roof drain's catchment: 0 takes the roof over it
        let mut a = v.area_m2.unwrap_or(0.0);
        let changed = crate::props::row(ui, "Catchment area", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut a)
                    .range(0.0..=100_000.0)
                    .speed(1.0)
                    .suffix(" m²"),
            )
            .on_hover_text(crate::i18n::tr(
                "0 takes the roof over the drain, shared among the drains on it",
            ))
            .changed()
        });
        if changed {
            v.area_m2 = (a > 0.0).then_some(a);
            label = "Catchment area";
        }
        let mut c = v.coef.unwrap_or(0.0);
        let changed = crate::props::row(ui, "Runoff coefficient", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut c).range(0.0..=1.0).speed(0.05),
            )
            .on_hover_text(crate::i18n::tr(
                "0 takes the roof's 1.0; a roof with a permeable top over 100 mm: type 0.5",
            ))
            .changed()
        });
        if changed {
            v.coef = (c > 0.0).then_some(c);
            label = "Runoff coefficient";
        }
    }
    if v.is_air_terminal() {
        let mut q = v.flow_m3h.unwrap_or(0.0);
        let changed = crate::props::row(ui, "Air flow", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut q)
                    .range(0.0..=20_000.0)
                    .speed(5.0)
                    .suffix(" m³/h"),
            )
            .on_hover_text(crate::i18n::tr(
                "0 shares the room's air flow among the room's terminals",
            ))
            .changed()
        });
        if changed {
            v.flow_m3h = (q > 0.0).then_some(q);
            label = "Air flow";
        }
        // a ceiling diffuser or valve: its duct goes up or down to the
        // ceiling's underside and follows it (George 2026-11-25)
        let mut under = v.under_ceiling;
        let changed = crate::props::row(ui, "Under the ceiling", |ui| {
            ui.checkbox(&mut under, "")
                .on_hover_text(crate::i18n::tr(
                    "The terminal sits at the underside of the ceiling over it (the suspended ceiling, else the slab) and follows it; its duct rises or drops to it, the run keeps its own height",
                ))
                .changed()
        });
        if changed {
            v.under_ceiling = under;
            label = "Under the ceiling";
        }
    }
    // a circulation pump: the maker's pump, and the way it pumps
    // (George 2026-12-04)
    if v.kind == "cerpadlo" {
        use creabim_services::circpump;
        let tr = crate::i18n::tr;
        let shown = v
            .product
            .as_deref()
            .and_then(circpump::by_id)
            .map_or(tr("Generic"), |p| p.full_name());
        crate::app::helpui::combo(ui, "Product")
            .selected_text(shown)
            .width(width)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(v.product.is_none(), tr("Generic"))
                    .clicked()
                    && v.product.is_some()
                {
                    v.product = None;
                    label = "Product";
                }
                let duty = if matches!(
                    pipe.kind(),
                    creabim_core::mep::SystemKind::HeatingSupply
                        | creabim_core::mep::SystemKind::HeatingReturn
                ) {
                    circpump::Duty::Heating
                } else {
                    circpump::Duty::HotWater
                };
                for p in circpump::all().iter().filter(|p| p.duty == duty) {
                    let on = v.product.as_deref() == Some(p.id);
                    let fits = match (v.flow_m3h, v.head_m) {
                        (Some(q), Some(h)) if !p.fits(q, h) => " ✘",
                        _ => "",
                    };
                    if ui
                        .selectable_label(on, format!("{}{fits}", p.full_name()))
                        .on_hover_text(format!("{} · {} · {}", p.article, p.connection, p.about))
                        .clicked()
                        && !on
                    {
                        v.product = Some(p.id.to_string());
                        label = "Product";
                    }
                }
            });
        if let (Some(q), Some(h)) = (v.flow_m3h, v.head_m) {
            crate::props::row(ui, "Duty point", |ui| {
                ui.label(format!(
                    "Q = {} l/h, H = {} m",
                    crate::i18n::num(q * 1000.0, 0),
                    crate::i18n::num(h, 2)
                ))
            });
        }
        let mut back = v.flow_back;
        let changed = crate::props::row(ui, "Reverse the flow", |ui| {
            ui.checkbox(&mut back, "").changed()
        });
        if changed {
            v.flow_back = back;
            label = "Reverse the flow";
        }
    }
    // a drain accessory of a maker's range: its product (George
    // 2026-12-09: "sortiment HL ... do knižnice")
    if creabim_services::drainacc::KINDS.contains(&v.kind.as_str())
        && creabim_services::fittings::is_drain(pipe.kind())
    {
        use creabim_services::drainacc;
        let tr = crate::i18n::tr;
        let d = pipe.outer_mm;
        let shown = drainacc::chosen(&v.kind, d, v.product.as_deref())
            .map_or(tr("Generic"), |p| format!("{} {}", p.article, p.name));
        crate::app::helpui::combo(ui, "Product")
            .selected_text(shown)
            .width(width)
            .show_ui(ui, |ui| {
                for p in drainacc::for_valve(&v.kind, d) {
                    let on = v.product.as_deref() == Some(p.id);
                    let flow = if p.flow_ls >= 0.1 {
                        format!(" · {} l/s", crate::i18n::num(p.flow_ls, 2))
                    } else {
                        String::new()
                    };
                    if ui
                        .selectable_label(on, format!("{} {}", p.article, p.name))
                        .on_hover_text(format!("{}{flow} · {}\n{}", p.maker, p.about, p.source))
                        .clicked()
                        && !on
                    {
                        v.product = Some(p.id.to_string());
                        label = "Product";
                    }
                }
            });
    }
    if matches!(v.kind.as_str(), "ventilator" | "vyustO" | "vyfukVzt") {
        use creabim_services::extractfans as xf;
        let tr = crate::i18n::tr;
        let list: Vec<(&str, String, &str)> = if v.kind == "ventilator" {
            xf::fans()
                .iter()
                .map(|f| (f.id, format!("{} {}", f.maker, f.name), f.about))
                .collect()
        } else {
            let of = if v.kind == "vyustO" {
                xf::valves()
            } else {
                xf::outlets()
            };
            // a product sold in sizes listed once, its size picked below
            // (George 2026-11-25)
            let mut seen: Vec<(&str, &str)> = vec![];
            of.iter()
                .filter(|a| {
                    let key = (a.maker, a.name);
                    let first = !seen.contains(&key);
                    seen.push(key);
                    first
                })
                .map(|a| (a.id, format!("{} {}", a.maker, a.name), a.about))
                .collect()
        };
        let chosen = v.product.as_deref().and_then(xf::valve);
        let family = |id: &str| {
            xf::valve(id).map(|a| (a.maker, a.name)) == chosen.map(|c| (c.maker, c.name))
        };
        let shown = list
            .iter()
            .find(|x| Some(x.0) == v.product.as_deref() || (chosen.is_some() && family(x.0)))
            .map_or(tr("Generic"), |x| x.1.clone());
        crate::app::helpui::combo(ui, "Product")
            .selected_text(shown)
            .width(width)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(v.product.is_none(), tr("Generic"))
                    .clicked()
                    && v.product.is_some()
                {
                    v.product = None;
                    v.preset = None;
                    label = "Product";
                }
                for (id, name, about) in &list {
                    let on = v.product.as_deref() == Some(*id)
                        || (v.kind != "ventilator" && chosen.is_some() && family(id));
                    if ui
                        .selectable_label(on, name)
                        .on_hover_text(*about)
                        .clicked()
                        && !on
                    {
                        v.product = Some(id.to_string());
                        v.preset = None;
                        label = "Product";
                    }
                }
            });
        // the size of a product sold in several
        if let Some(a) = chosen.filter(|a| v.kind != "ventilator" && a.sizes().len() > 1) {
            crate::app::helpui::combo(ui, "Size")
                .selected_text(format!("Ø{:.0}", a.dn))
                .width(width)
                .show_ui(ui, |ui| {
                    for s in a.sizes() {
                        let on = s.id == a.id;
                        if ui
                            .selectable_label(on, format!("Ø{:.0}", s.dn))
                            .on_hover_text(s.about)
                            .clicked()
                            && !on
                        {
                            v.product = Some(s.id.to_string());
                            label = "Product";
                        }
                    }
                });
        }
        if let Some(f) = v
            .product
            .as_deref()
            .and_then(xf::fan)
            .filter(|f| f.speeds.len() > 1)
        {
            let now = f.speed(v.preset.as_deref()).name;
            crate::app::helpui::combo(ui, "Speed")
                .selected_text(now)
                .width(width)
                .show_ui(ui, |ui| {
                    for sp in f.speeds {
                        let text = format!("{} ({} m³/h, {} W)", sp.name, sp.q_free, sp.watts);
                        if ui.selectable_label(now == sp.name, text).clicked() && now != sp.name {
                            v.preset = Some(sp.name.to_string());
                            label = "Speed";
                        }
                    }
                });
        }
    }
    let products: Vec<&creabim_services::herzvalves::HerzValve> =
        creabim_services::herzvalves::all()
            .iter()
            .filter(|h| h.kind == v.kind)
            .collect();
    if !products.is_empty() {
        use creabim_services::herzvalves;
        let tr = crate::i18n::tr;
        let dn = herzvalves::dn_for(pipe.outer_mm, pipe.inner_mm);
        let shown = match v.product.as_deref() {
            None => tr("HERZ default on HERZ pipes"),
            Some("") => tr("Generic valve"),
            Some(id) => herzvalves::by_id(id).map_or(id.to_string(), |h| h.name.to_string()),
        };
        crate::app::helpui::combo(ui, "Product")
            .selected_text(shown)
            .width(width)
            .show_ui(ui, |ui| {
                let mut set = |ui: &mut egui::Ui, p: Option<String>, text: String| {
                    if ui.selectable_label(v.product == p, text).clicked() && v.product != p {
                        v.product = p;
                        v.preset = None;
                        label = "Product";
                    }
                };
                set(ui, None, tr("HERZ default on HERZ pipes"));
                set(ui, Some(String::new()), tr("Generic valve"));
                for h in &products {
                    let z = h.size_for(dn);
                    set(
                        ui,
                        Some(h.id.to_string()),
                        format!("{} DN {} ({})", h.name, z.dn, z.code),
                    );
                }
            });
        let chosen = match v.product.as_deref() {
            Some("") => None,
            Some(id) => herzvalves::by_id(id),
            None => products.first().copied().filter(|_| {
                creabim_services::pipe_types::by_id(&pipe.pipe_type)
                    .and_then(|t| t.manufacturer.as_deref())
                    .is_some_and(|m| m.starts_with("HERZ"))
            }),
        };
        let chosen = match (v.product.as_deref(), chosen) {
            (None, Some(_)) => {
                let medium = match pipe.kind() {
                    creabim_core::mep::SystemKind::CoolingSupply
                    | creabim_core::mep::SystemKind::CoolingReturn => "chlad",
                    creabim_core::mep::SystemKind::HeatingSupply
                    | creabim_core::mep::SystemKind::HeatingReturn => "ukur",
                    _ => "voda",
                };
                herzvalves::default_for(&v.kind, medium, dn)
            }
            (_, c) => c,
        };
        if let Some(h) = chosen {
            let z = h.size_for(dn);
            let pre = h.presets_of(z);
            if !pre.is_empty() {
                let now = v.preset.clone().unwrap_or_default();
                crate::app::helpui::combo(ui, "Presetting")
                    .selected_text(if now.is_empty() {
                        tr("wide open")
                    } else {
                        now.clone()
                    })
                    .width(width)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(now.is_empty(), tr("wide open"))
                            .clicked()
                            && !now.is_empty()
                        {
                            v.preset = None;
                            label = "Presetting";
                        }
                        for (p, kv) in pre {
                            let text = format!("{p} (kv {})", crate::i18n::num(*kv, 3));
                            if ui.selectable_label(now == *p, text).clicked() && now != *p {
                                v.preset = Some(p.to_string());
                                label = "Presetting";
                            }
                        }
                    });
            } else if z.kvs > 0.0 {
                crate::props::row(ui, "kvs", |ui| {
                    ui.label(format!("{} m³/h", crate::i18n::num(z.kvs, 2)))
                });
            }
        }
    }
    if v.kind == "spotrebic" {
        let mut q = v.power_kw.unwrap_or(0.0);
        let changed = crate::props::row(ui, "Heat input", |ui| {
            crate::props::fill(
                ui,
                egui::DragValue::new(&mut q)
                    .range(0.0..=2000.0)
                    .speed(0.5)
                    .suffix(" kW"),
            )
            .on_hover_text(crate::i18n::tr(
                "0 takes it from the appliance's name: a boiler 25 kW, a cooker 8 kW...",
            ))
            .changed()
        });
        if changed {
            v.power_kw = (q > 0.0).then_some(q);
            label = "Heat input";
        }
        const CATS: [&str; 5] = [
            "by its name",
            "Cooking (k1)",
            "Water heater, local heater (whole)",
            "Heating boiler (k3)",
            "Industrial (whole)",
        ];
        let now = v.gas_cat.unwrap_or(0).min(4) as usize;
        crate::app::helpui::combo(ui, "Diversity category")
            .selected_text(crate::i18n::tr(CATS[now]))
            .width(width)
            .show_ui(ui, |ui| {
                for (i, c) in CATS.iter().enumerate() {
                    if ui.selectable_label(now == i, crate::i18n::tr(c)).clicked() && now != i {
                        v.gas_cat = (i > 0).then_some(i as u8);
                        label = "Diversity category";
                    }
                }
            });
    }
    if v.kind == "hydrant" {
        let now = v.hydrant_def();
        crate::app::helpui::combo(ui, "Hose system")
            .selected_text(now.name)
            .width(width)
            .show_ui(ui, |ui| {
                for h in &creabim_core::mep::HYDRANTS {
                    let text = format!("{} ({} l/s)", h.name, crate::i18n::num(h.q_ls, 1));
                    if ui.selectable_label(now.code == h.code, text).clicked() && now.code != h.code
                    {
                        v.hydrant = Some(h.code.into());
                        label = "Hose system";
                    }
                }
            });
    }
    if let Some(k) = this {
        crate::props::row(ui, "System", |ui| {
            ui.label(format!("{} DN {:.0}", pipe.system, pipe.nominal_mm))
        });
        if let Some(z) = k.zeta {
            crate::props::row(ui, "Loss coefficient ζ", |ui| {
                ui.label(crate::i18n::num(z, 1))
            });
        }
        if !k.norm.is_empty() {
            crate::props::row(ui, "Standard", |ui| ui.label(k.norm));
        }
    }
    label
}

/// The pipe's fields; the name of the change, or "" for none.
/// The edit label of a level pipe's one height: the run at that height
/// goes along ([`crate::pipeedit::heights_changed`]).
pub const RUN_HEIGHT: &str = "Pipe run height";

const WHOLE_RUN: &str = "pipe.heights.whole_run";

/// Whether a level pipe's new height takes the whole run at its height
/// along (on unless switched off, the choice kept).
pub fn whole_run(ui: &egui::Ui) -> bool {
    ui.data_mut(|d| *d.get_persisted_mut_or_insert_with(egui::Id::new(WHOLE_RUN), || true))
}

pub fn pipe_fields(ui: &mut egui::Ui, p: &mut Pipe, floor: f64) -> &'static str {
    let mut label = "";
    let width = ui.available_width().min(220.0);
    let current = p.system_def();
    crate::app::helpui::combo(ui, "System")
        .selected_text(crate::i18n::tw(match current {
            Some(s) => format!("{} – {}", s.code, crate::i18n::tr(s.name)),
            None => p.system.clone(),
        }))
        .width(width)
        .show_ui(ui, |ui| {
            for s in systems() {
                let text = format!("{} – {}", s.code, crate::i18n::tr(s.name));
                if ui.selectable_label(p.system == s.code, text).clicked() && p.system != s.code {
                    let was = medium(p.kind());
                    p.system = s.code.into();
                    // another medium takes its own pipe
                    if medium(s.kind) != was {
                        if let Some(t) = pipe_types::by_id(s.pipe_type) {
                            set_size(p, t, s.nominal_mm);
                        }
                    }
                    label = "Pipe system";
                }
            }
        });
    let types: Vec<&PipeType> = pipe_types::for_medium(medium(p.kind())).collect();
    let this = pipe_types::by_id(&p.pipe_type);
    crate::app::helpui::combo(ui, "Pipe type")
        .selected_text(crate::i18n::tw(
            this.map_or(p.pipe_type.clone(), |t| t.name.clone()),
        ))
        .width(width)
        .show_ui(ui, |ui| {
            for t in &types {
                let r = ui.selectable_label(p.pipe_type == t.id, crate::i18n::tw(t.name.clone()));
                let r = r.on_hover_text(crate::i18n::tr(&format!("{}\n{}", t.joint, t.standards)));
                if r.clicked() && p.pipe_type != t.id {
                    set_type(p, t);
                    label = "Pipe type";
                }
            }
        });
    if let Some(t) = this.filter(|t| t.shape == Some(pipe_types::DuctShape::Rect)) {
        // a rectangular duct: only the sizes made, width × height together
        crate::app::helpui::combo(ui, "Size")
            .selected_text(size_label(p))
            .width(width)
            .show_ui(ui, |ui| {
                for &(w, h) in creabim_services::ductsizing::RECT_SIZES {
                    let on = (w - p.nominal_mm).abs() < 0.5
                        && p.height_mm.is_some_and(|x| (x - h).abs() < 0.5);
                    if ui.selectable_label(on, t.size_label(w, Some(h))).clicked() {
                        set_size(p, t, w);
                        p.height_mm = Some(h);
                        label = "Pipe size";
                    }
                }
            });
    } else if let Some(t) = this {
        crate::app::helpui::combo(ui, "Size")
            .selected_text(size_label(p))
            .width(width)
            .show_ui(ui, |ui| {
                for s in &t.sizes {
                    let text = t.size_label(s.nominal_mm, p.height_mm);
                    if ui
                        .selectable_label((s.nominal_mm - p.nominal_mm).abs() < 1e-6, text)
                        .clicked()
                    {
                        set_size(p, t, s.nominal_mm);
                        label = "Pipe size";
                    }
                }
            });
    }
    // insulation: its system's (for the schedule), or a thickness picked
    if p.height_mm.is_none() {
        let auto = creabim_core::mep::default_insulation_mm(
            p.kind(),
            &p.pipe_type,
            p.outer_mm,
            p.inner_mm,
        );
        let mm = |v: f64| {
            if v > 0.0 {
                format!("{v:.0} mm")
            } else {
                crate::i18n::tr("none")
            }
        };
        let shown = if p.insulation_is_auto() {
            format!("{} ({})", crate::i18n::tr("by its system"), mm(auto))
        } else {
            mm(p.insulation_mm)
        };
        // one row, its label at the left (George 2026-12-03 saw the
        // combo's key "pipe.insulation" written beside it)
        crate::app::helpui::combo(ui, "Insulation")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(
                        p.insulation_is_auto(),
                        format!("{} ({})", crate::i18n::tr("by its system"), mm(auto)),
                    )
                    .on_hover_text(crate::i18n::tr("Hot water, circulation and heating: heat insulation; cold water and cooling: against condensation; drainage, gas and underfloor heating: none. Counted in the fittings schedule."))
                    .clicked()
                {
                    p.insulation_mm = 0.0;
                    p.insulation_set = false;
                    label = "Pipe insulation";
                }
                for v in creabim_core::mep::INSULATION_CHOICES {
                    let on = !p.insulation_is_auto() && p.insulation_mm == v;
                    if ui.selectable_label(on, mm(v)).clicked() {
                        p.insulation_mm = v;
                        p.insulation_set = true;
                        label = "Pipe insulation";
                    }
                }
            });
    } else {
        let mut ins = p.insulation_mm / 1000.0;
        if num(ui, "Insulation", &mut ins, 0.0, 0.2) {
            p.insulation_mm = (ins * 1000.0).round();
            p.insulation_set = true;
            label = "Pipe insulation";
        }
    }
    // a drain's changes of direction: 45° elbows at most (2×45° for a
    // square one) by the rule (upright yes, lying no), or as picked here
    // (George 2026-12-10: "2×45° daj na výber ... aj vo zvislom smere")
    if p.kind().is_gravity() {
        let choices = [
            (
                None,
                "by the rule: stack foot, top and offsets 2×45°, lying corners one elbow",
            ),
            (Some(true), "2×45° (elbows of 45° at most)"),
            (Some(false), "one elbow as drawn"),
        ];
        let now = choices.iter().find(|c| c.0 == p.turn45).map_or("", |c| c.1);
        crate::app::helpui::combo(ui, "Changes of direction")
            .selected_text(crate::i18n::tr(now))
            .width(width)
            .show_ui(ui, |ui| {
                for (v, text) in choices {
                    let r = ui
                        .selectable_label(p.turn45 == v, crate::i18n::tr(text))
                        .on_hover_text(crate::i18n::tr("At both ends of this pipe. Over 45° the water jumps (Sokol, Peráčková 2023); Wavin AS+ manual: a stack's foot of two 45° elbows and a 250 mm calming stretch."));
                    if r.clicked() && p.turn45 != v {
                        p.turn45 = v;
                        label = "Changes of direction";
                    }
                }
            });
    }
    let upright = p.start.truncate().distance(p.end.truncate()) < 1e-6;
    if upright {
        // a riser: its bottom and top, whichever end each is, always from
        // ±0,000, so that a piece of stack in the storey above goes down
        // into the one below as easily as up (George 2026-12-10: "pri
        // stúpačke by sa mala zadávať vždy spodný aj horný bod od ±0.000")
        let low_first = p.start.z <= p.end.z;
        let (mut lo, mut hi) = (
            p.start.z.min(p.end.z) + floor,
            p.start.z.max(p.end.z) + floor,
        );
        crate::props::row(ui, "Heights from", |ui| {
            ui.label("±0,000").on_hover_text(crate::i18n::tr(
                "A riser's bottom and top are always from ±0,000, whichever storey it is in.",
            ));
        });
        if num(ui, "Bottom point", &mut lo, -50.0, 200.0)
            | num(ui, "Top point", &mut hi, -50.0, 200.0)
        {
            let (lo, hi) = (lo - floor, hi - floor);
            if low_first {
                (p.start.z, p.end.z) = (lo, hi);
            } else {
                (p.start.z, p.end.z) = (hi, lo);
            }
            label = "Pipe height";
        }
    } else {
        // heights from the storey's floor or from ±0,000, the choice kept
        // (George 2026-12-09)
        let key = egui::Id::new("pipe.heights.datum");
        let mut datum = ui.data_mut(|d| *d.get_persisted_mut_or_default::<bool>(key));
        crate::props::row(ui, "Heights from", |ui| {
            ui.radio_value(&mut datum, false, crate::i18n::tr("storey floor"));
            ui.radio_value(&mut datum, true, "±0,000");
        });
        ui.data_mut(|d| d.insert_persisted(key, datum));
        let off = if datum { floor } else { 0.0 };
        // a level pipe: one height for both its ends, the run at that
        // height going along (George 2026-12-10: "celú trasu v tej výške
        // 400 mm posunúť na 450 mm")
        if (p.start.z - p.end.z).abs() < 1e-6 {
            let mut h = p.start.z + off;
            if num(ui, "Height", &mut h, -50.0, 200.0) {
                p.start.z = h - off;
                p.end.z = h - off;
                label = RUN_HEIGHT;
            }
            let mut whole = whole_run(ui);
            let was = whole;
            crate::props::row(ui, "", |ui| {
                ui.checkbox(&mut whole, crate::i18n::tr("Whole run at this height"))
                    .on_hover_text(crate::i18n::tr(
                        "The pipes joined to it at the same height go along, branches too; the pipes up to the fixtures and the risers stretch and stay joined. Off: only the selected pipes.",
                    ));
            });
            if whole != was {
                ui.data_mut(|d| d.insert_persisted(egui::Id::new(WHOLE_RUN), whole));
            }
        }
        let (mut a, mut b) = (p.start.z + off, p.end.z + off);
        if num(ui, "Start height", &mut a, -50.0, 200.0)
            | num(ui, "End height", &mut b, -50.0, 200.0)
        {
            p.start.z = a - off;
            p.end.z = b - off;
            label = "Pipe height";
        }
    }
    // a drain's fall in per cent: typed, its end drops or rises to it
    let run = p.start.truncate().distance(p.end.truncate());
    if p.kind().is_gravity() && run > 1e-6 {
        let mut pct = (p.fall_pct() * 100.0).round() / 100.0;
        crate::props::row(ui, "Slope", |ui| {
            if ui
                .add(
                    egui::DragValue::new(&mut pct)
                        .speed(0.1)
                        .update_while_editing(false)
                        .range(-100.0..=100.0)
                        .suffix(" %"),
                )
                .changed()
            {
                p.end.z = p.start.z - run * pct / 100.0;
                label = "Pipe slope";
            }
        });
    }
    ui.label(
        egui::RichText::new(crate::i18n::tr(&format!(
            "{}: {:.2} m",
            crate::i18n::tr("Length"),
            p.length()
        )))
        .weak(),
    );
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::ElementId;

    fn pipe() -> Pipe {
        Pipe {
            level: ElementId::new(),
            system: "SV".into(),
            start: DVec3::new(0.0, 0.0, 0.3),
            end: DVec3::new(3.0, 0.0, 0.3),
            pipe_type: "HERZ".into(),
            nominal_mm: 16.0,
            outer_mm: 20.0,
            inner_mm: 16.0,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        }
    }

    #[test]
    fn every_system_offers_its_default_type() {
        for s in systems() {
            let t = pipe_types::by_id(s.pipe_type).expect(s.pipe_type);
            assert!(t.media.contains(&medium(s.kind)), "{}", s.code);
            assert!(t.size(s.nominal_mm).is_some(), "{}", s.code);
        }
    }

    #[test]
    fn a_new_type_keeps_the_outside_diameter() {
        let mut p = pipe();
        set_type(&mut p, pipe_types::by_id("PPR").unwrap());
        assert_eq!((p.pipe_type.as_str(), p.outer_mm), ("PPR", 20.0));
        assert!(p.inner_mm < 20.0);
        set_size(&mut p, pipe_types::by_id("VZH").unwrap(), 400.0);
        assert_eq!(p.height_mm, Some(200.0));
        assert_eq!(size_label(&p), "400×200");
    }
}

/// Which point of a vertical pipe (a riser, a drop) a click on it in
/// plan takes, where both its ends fall on one point (George 2026-11-30).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RiserPick {
    /// At the height the run is at (or the bar's, starting): a tee there
    /// when it lies within the riser, else its nearer end.
    #[default]
    Auto,
    /// Its bottom end: on into the floor from there.
    Bottom,
    /// Its top end.
    Top,
}

impl RiserPick {
    pub const ALL: [RiserPick; 3] = [RiserPick::Auto, RiserPick::Bottom, RiserPick::Top];

    pub fn code(self) -> &'static str {
        match self {
            RiserPick::Auto => "auto",
            RiserPick::Bottom => "bottom",
            RiserPick::Top => "top",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            RiserPick::Auto => "At the run's height",
            RiserPick::Bottom => "Bottom end",
            RiserPick::Top => "Top end",
        }
    }

    /// The point of a riser from `lo` to `hi` (heights) this takes for a
    /// run at `z`, and whether it is in the riser's middle (a tee).
    pub fn height(self, lo: f64, hi: f64, z: f64) -> (f64, bool) {
        match self {
            RiserPick::Bottom => (lo, false),
            RiserPick::Top => (hi, false),
            RiserPick::Auto if z > lo + 0.01 && z < hi - 0.01 => (z, true),
            RiserPick::Auto if (z - lo).abs() <= (z - hi).abs() => (lo, false),
            RiserPick::Auto => (hi, false),
        }
    }
}

/// What the Pipe tool draws next, set in its bar.
#[derive(Clone, Debug)]
pub struct PipeDraft {
    /// The system's code.
    pub system: String,
    pub pipe_type: String,
    pub nominal_mm: f64,
    /// A rectangular duct's height, mm (its width is `nominal_mm`): a
    /// size made, [`creabim_services::ductsizing::RECT_SIZES`].
    pub duct_h: Option<f64>,
    /// Height of the axis above the floor where a run starts, m.
    pub height: f64,
    /// Where the run's last pipe ended, so the next starts there (a drain
    /// keeps falling); none at a run's start.
    pub last_z: Option<f64>,
    /// The height was changed while a run is being drawn: the next click
    /// first rises or drops to it where the run is.
    pub height_set: bool,
    /// A duct's run started on nothing begins at an air terminal under
    /// the ceiling there: the run rises or drops from it to the height
    /// set (George 2026-11-25).
    pub terminal_start: bool,
    /// Where the run being drawn began at such a terminal.
    pub terminal_at: Option<DVec2>,
    /// How much a drain falls along its run, per cent; nothing for the
    /// systems under pressure.
    pub slope_pct: f64,
    /// Which point of a riser a click on it takes.
    pub riser_pick: RiserPick,
    /// Draw new pipes, or offset or join ones drawn.
    pub mode: crate::pipeedit::PipeMode,
    /// The pipe and point of the first click of an offset or a join.
    pub edit_first: Option<(ElementId, DVec3)>,
    /// A drain run drawn against the flow: begun on a stack or a drain
    /// already drawn (a tee in it, or its upper end), it climbs by its
    /// slope towards the fixture it goes to (George 2026-12-04: stacks
    /// first, then the fixtures joined to them one by one).
    pub upstream: bool,
    /// Which way new pipes slope, as Revit's Slope Off / Up / Down
    /// (George 2026-12-06): drains down by default, the rest level.
    pub slope_dir: SlopeDir,
    /// Ending on a pipe or outlet at another height: a vertical piece
    /// there (the slope kept) or the last pipe sloped straight to it.
    pub offset_join: OffsetJoin,
    /// A drain branch ending on a stack: its own branch fitting at the
    /// maker's distance from the others, or one shared with the branch
    /// next to it (George 2026-12-11), put right by the program.
    pub stack_join: crate::stackjoin::StackJoin,
    /// A run begun on an outlet or pipe takes its height (Revit's
    /// Inherit Elevation); off, it rises or drops there to the Height set.
    pub inherit_height: bool,
    /// ... and its size (Inherit Size); off, the size set in the bar.
    pub inherit_size: bool,
    /// Runs start and end on outlets and pipes under the click
    /// (Automatically Connect); off, beside them without joining.
    pub auto_connect: bool,
    /// A riser's place clicked, its bottom and top being asked.
    pub riser_ask: Option<RiserAsk>,
    /// The bottom and top typed for the last riser, offered for the next.
    pub riser_span: Option<RiserSpan>,
}

/// Where a riser was clicked, waiting for its bottom and top.
#[derive(Clone, Debug)]
pub struct RiserAsk {
    pub level: ElementId,
    pub at: DVec2,
    /// Frames the dialog has been shown: the click's own keys do not
    /// confirm it.
    pub shown: u32,
    /// The storeys the span typed goes through, kept while it stays the
    /// same, not worked out every frame: (bottom, top) from ±0,000 in mm,
    /// their names.
    pub storeys: Option<((i64, i64), String)>,
}

/// A riser's bottom and top, m, as typed: from the floor of the storey
/// it is placed in, or from ±0,000 (George 2026-12-09).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiserSpan {
    pub datum: bool,
    pub lo: f64,
    pub hi: f64,
}

/// Which way new pipes slope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlopeDir {
    Off,
    Down,
    Up,
}

impl SlopeDir {
    pub const ALL: [SlopeDir; 3] = [SlopeDir::Off, SlopeDir::Down, SlopeDir::Up];
    pub fn code(self) -> &'static str {
        match self {
            SlopeDir::Off => "off",
            SlopeDir::Down => "down",
            SlopeDir::Up => "up",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            SlopeDir::Off => "Slope off",
            SlopeDir::Down => "Slope down",
            SlopeDir::Up => "Slope up",
        }
    }
}

/// How a run ends on a pipe or outlet at another height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OffsetJoin {
    /// A vertical piece where it meets it; the run's slope kept.
    #[default]
    AddVertical,
    /// The last pipe sloped straight to it.
    ChangeSlope,
}

impl OffsetJoin {
    pub const ALL: [OffsetJoin; 2] = [OffsetJoin::AddVertical, OffsetJoin::ChangeSlope];
    pub fn code(self) -> &'static str {
        match self {
            OffsetJoin::AddVertical => "vertical",
            OffsetJoin::ChangeSlope => "slope",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            OffsetJoin::AddVertical => "Add vertical",
            OffsetJoin::ChangeSlope => "Change slope",
        }
    }
}

impl Default for PipeDraft {
    fn default() -> Self {
        Self::for_system(&systems()[0])
    }
}

impl PipeDraft {
    /// A system's defaults: its pipe type, size and height.
    pub fn for_system(s: &creabim_core::mep::SystemDef) -> Self {
        PipeDraft {
            system: s.code.into(),
            pipe_type: s.pipe_type.into(),
            nominal_mm: s.nominal_mm,
            duct_h: None,
            height: s.height,
            last_z: None,
            height_set: false,
            terminal_start: true,
            terminal_at: None,
            slope_pct: s.slope_pct,
            riser_pick: RiserPick::Auto,
            mode: Default::default(),
            edit_first: None,
            upstream: false,
            slope_dir: if s.slope_pct > 0.0 {
                SlopeDir::Down
            } else {
                SlopeDir::Off
            },
            offset_join: OffsetJoin::AddVertical,
            stack_join: Default::default(),
            inherit_height: true,
            inherit_size: true,
            auto_connect: true,
            riser_ask: None,
            riser_span: None,
        }
    }

    /// The bar's own choices, kept when the system changes.
    pub fn keep_choices(&mut self, from: &PipeDraft) {
        self.riser_pick = from.riser_pick;
        self.offset_join = from.offset_join;
        self.stack_join = from.stack_join;
        self.inherit_height = from.inherit_height;
        self.inherit_size = from.inherit_size;
        self.auto_connect = from.auto_connect;
        self.riser_span = from.riser_span;
    }

    /// Does the system run by gravity, so its pipes are drawn falling?
    pub fn is_air(&self) -> bool {
        matches!(self.kind(), SystemKind::AirSupply | SystemKind::AirExhaust)
    }

    pub fn falls(&self) -> bool {
        self.slope_dir != SlopeDir::Off && self.slope_pct > 0.0
    }

    pub fn system_def(&self) -> Option<&'static creabim_core::mep::SystemDef> {
        creabim_core::mep::system(&self.system)
    }

    pub fn kind(&self) -> SystemKind {
        self.system_def().map_or(SystemKind::Other, |s| s.kind)
    }

    pub fn pipe_type(&self) -> Option<&'static PipeType> {
        pipe_types::by_id(&self.pipe_type)
    }

    /// The size label shown in the bar: "20x2".
    pub fn size_label(&self) -> String {
        self.pipe_type().map_or_else(
            || format!("{:.0}", self.nominal_mm),
            |t| t.size_label(self.nominal_mm, self.rect_h()),
        )
    }

    /// The height of the rectangular duct drawn, mm: the one picked, else
    /// the one made with its width; none for a round pipe.
    pub fn rect_h(&self) -> Option<f64> {
        let rect = self.pipe_type()?.shape == Some(pipe_types::DuctShape::Rect);
        rect.then(|| {
            self.duct_h.unwrap_or_else(|| {
                let w = self.nominal_mm;
                creabim_services::ductsizing::rect_height(w, w / 2.0).unwrap_or(w / 2.0)
            })
        })
    }

    /// The height the run is at now, m above the floor.
    pub fn z_now(&self) -> f64 {
        self.last_z.unwrap_or(self.height)
    }

    /// The riser the next click draws first: from where the run is to
    /// the height set since, as (from, to).
    pub fn rise(&self) -> Option<(f64, f64)> {
        let z = self.z_now();
        (self.height_set && (self.height - z).abs() > 1e-3).then_some((z, self.height))
    }

    /// The height the next pipe starts at: the height set for it, else
    /// where the run is.
    pub fn z_next(&self) -> f64 {
        self.rise().map_or(self.z_now(), |r| r.1)
    }

    /// A vertical pipe at `at` from `z0` to `z1`.
    pub fn riser(&self, level: ElementId, at: DVec2, z0: f64, z1: f64) -> Pipe {
        let mut p = self.pipe(level, at, at);
        p.start = at.extend(z0);
        p.end = at.extend(z1);
        p
    }

    /// A pipe from `a` to `b` (plan points) on `level`: level, or for a
    /// drain falling by its system's slope from where the run is.
    pub fn pipe(&self, level: ElementId, a: DVec2, b: DVec2) -> Pipe {
        let z0 = self.z_next();
        let fall = match self.slope_dir {
            SlopeDir::Off => 0.0,
            SlopeDir::Down => self.slope_pct,
            SlopeDir::Up => -self.slope_pct,
        } / 100.0;
        // against the flow it climbs to the fixture: it falls the other way
        let fall = if self.upstream { -fall } else { fall };
        let z1 = z0 - fall * a.distance(b);
        let mut p = Pipe {
            level,
            system: self.system.clone(),
            start: a.extend(z0),
            end: b.extend(z1),
            pipe_type: self.pipe_type.clone(),
            nominal_mm: self.nominal_mm,
            outer_mm: self.nominal_mm,
            inner_mm: self.nominal_mm,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        };
        if let Some(t) = self.pipe_type() {
            p.height_mm = self.rect_h();
            set_size(&mut p, t, self.nominal_mm);
        }
        p
    }
}

use creabim_core::{Document, Element, ElementId, ElementKind, ModelError, Transaction};
use glam::{DVec2, DVec3};

/// How near a click must be to a fixture's connector to join it, m.
const CONNECTOR_REACH: f64 = 0.05;

/// The fixture connector on `level` a click at `p` joins: one of the
/// `system` the tool draws within reach first, then that system's on the
/// object clicked anywhere on (a click on a basin with cold water set
/// takes its cold water, at its height, George 2026-11-23), then any
/// other within reach.
pub fn connector_at(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    system: Option<&str>,
) -> Option<creabim_core::fixture::Connector> {
    let mut best: Option<(f64, creabim_core::fixture::Connector)> = None;
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        if o.level != level {
            continue;
        }
        let conns = creabim_core::fixture::connectors(model, e);
        if conns.is_empty() {
            continue;
        }
        // on the object: inside its outline in plan
        let on = creabim_core::objects::type_of(model, e).is_some_and(|t| {
            let (lo, hi) = t.bounds();
            let d = p - o.position;
            let (s, c) = (-o.rotation.to_radians()).sin_cos();
            let q = DVec2::new(d.x * c - d.y * s, d.x * s + d.y * c);
            q.x >= lo.x && q.x <= hi.x && q.y >= lo.y && q.y <= hi.y
        });
        for c in conns {
            let d = c.at.truncate().distance(p);
            let fits = system.is_none_or(|s| c.kind.code() == s);
            let key = match (d <= CONNECTOR_REACH, fits, on) {
                (true, true, _) => d,
                (false, true, true) if system.is_some() => 1.0 + d,
                (true, false, _) => 2.0 + d,
                _ => continue,
            };
            if best.as_ref().is_none_or(|b| key < b.0) {
                best = Some((key, c));
            }
        }
    }
    best.map(|b| b.1)
}

/// Does an air terminal sit at the duct end `at` (heights above its
/// level)?
fn terminal_end(model: &creabim_core::Model, at: DVec3) -> bool {
    model.iter().any(|e| match &e.kind {
        ElementKind::Valve(v) if v.is_air_terminal() => match model.get(v.pipe).map(|x| &x.kind) {
            Some(ElementKind::Pipe(p)) => {
                let end = if v.t < 0.5 { p.start } else { p.end };
                end.distance(at) < 0.01
            }
            _ => false,
        },
        _ => false,
    })
}

/// How near a click must be to a pipe's end or axis to join it, m.
const PIPE_REACH: f64 = 0.12;

/// Where a click joins a pipe already drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PipeNode {
    /// On the pipe's axis, heights above its level.
    pub at: DVec3,
    pub system: String,
    pub pipe_type: String,
    pub nominal_mm: f64,
    /// A rectangular duct's height, mm.
    pub height_mm: Option<f64>,
}

/// The place on a pipe of `level` a click at `p` joins: an end within
/// reach first, else the nearest point of an axis. Of ends one over the
/// other (a riser's) the one nearest the height `z`. Only pipes of
/// `system`, where one is given.
#[cfg(test)]
pub fn pipe_node_at(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    z: f64,
    system: Option<&str>,
) -> Option<PipeNode> {
    pipe_node_picking(model, level, p, z, system, RiserPick::Auto)
}

/// [`pipe_node_at`], a vertical pipe within reach taking the point `pick`
/// says: in plan both its ends and every point between are one point,
/// so the riser itself goes first there, at the height picked (a tee in
/// its middle, its bottom to go on into the floor), before the ends of
/// the pipes joined to it (George 2026-11-30).
pub fn pipe_node_picking(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    z: f64,
    system: Option<&str>,
    pick: RiserPick,
) -> Option<PipeNode> {
    // the riser's stack, its pieces one over another taken as one
    let riser = stack_at(model, level, p, system).map(|st| {
        let (h, _) = pick.height(st.lo, st.hi, z);
        // within 2 cm of the stack's end: at the end (its bend takes the
        // tee), not a sliver of riser below it (George 2026-12-02: his
        // circulation at −0,08 by a hot water riser bent at −0,09)
        let h = if (h - st.lo).abs() < 0.02 {
            st.lo
        } else if (st.hi - h).abs() < 0.02 {
            st.hi
        } else {
            h
        };
        let piece = st
            .pieces
            .iter()
            .find(|q| h >= q.start.z.min(q.end.z) - 1e-6 && h <= q.start.z.max(q.end.z) + 1e-6)
            .unwrap_or(&st.pieces[0]);
        (
            st.at.distance(p),
            PipeNode {
                at: st.at.extend(h),
                system: piece.system.clone(),
                pipe_type: piece.pipe_type.clone(),
                nominal_mm: piece.nominal_mm,
                height_mm: piece.height_mm,
            },
        )
    });
    let mut best: Option<(bool, f64, PipeNode)> = None;
    for e in model.iter() {
        let ElementKind::Pipe(q) = &e.kind else {
            continue;
        };
        // the underfloor heating's own pipes are laid by its design:
        // nothing joins onto them
        if system.is_some_and(|s| s != q.system) || creabim_core::mep::is_ufh(e) {
            continue;
        }
        // another level's too where it runs in this storey, in this
        // level's heights
        let Some(up) = lift_into(model, q, level) else {
            continue;
        };
        let mut q = q.clone();
        q.start.z += up;
        q.end.z += up;
        let q = &q;
        let node = |at: DVec3| PipeNode {
            at,
            system: q.system.clone(),
            pipe_type: q.pipe_type.clone(),
            nominal_mm: q.nominal_mm,
            height_mm: q.height_mm,
        };
        let (a, b) = (q.start.truncate(), q.end.truncate());
        if a.distance(b) < 1e-6 {
            continue;
        }
        let mut offer = |end: bool, d: f64, at: DVec3| {
            if d > PIPE_REACH {
                return;
            }
            // ends before axes; then the nearer in plan, then in height
            let key = (!end, d + (at.z - z).abs() * 1e-3);
            if best.as_ref().is_none_or(|b| (!b.0, b.1) > key) {
                best = Some((end, key.1, node(at)));
            }
        };
        for at in [q.start, q.end] {
            offer(true, at.truncate().distance(p), at);
        }
        let run = b - a;
        let len2 = run.length_squared();
        let t = ((p - a).dot(run) / len2).clamp(0.0, 1.0);
        let on = q.start + (q.end - q.start) * t;
        offer(false, on.truncate().distance(p), on);
    }
    // the riser, unless another pipe's point is plainly nearer in plan
    match (riser, best) {
        (Some(r), Some(b)) if b.1 < r.0 - 0.01 => Some(b.2),
        (Some(r), _) => Some(r.1),
        (None, b) => b.map(|b| b.2),
    }
}

/// The pipe a run started at `p` goes on from: one of the system set,
/// else (the circulation) one of the system it joins, where it starts
/// with a tee. Never one of another system: the run keeps the system in
/// the bar. A water run begun by a heating pipe turned into heating
/// (George 2026-11-30), a sewer stack begun by a water riser into water
/// (George 2026-12-04: "pri kreslení kanalizácie nemôže prepnúť na
/// vodu").
fn start_node(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    draft: &PipeDraft,
) -> Option<PipeNode> {
    pipe_node_picking(
        model,
        level,
        p,
        draft.height,
        Some(&draft.system),
        draft.riser_pick,
    )
    .or_else(|| {
        joins_onto(&draft.system).and_then(|o| {
            pipe_node_picking(model, level, p, draft.height, Some(o), draft.riser_pick)
        })
    })
}

/// May a run of `system` meet a pipe of `other` at a fitting: its own,
/// or the one it joins (the circulation the hot water)?
pub fn may_join(system: &str, other: &str) -> bool {
    system == other || joins_onto(system) == Some(other) || joins_onto(other) == Some(system)
}

/// The system a run of `system` may also end on, besides its own: the
/// circulation (C) ends on the hot water (TV) it keeps hot, with a tee
/// there (George 2026-12-01: his circulation stopped by the hot water,
/// not joined to it).
pub fn joins_onto(system: &str) -> Option<&'static str> {
    match system {
        "C" => Some("TV"),
        _ => None,
    }
}

/// The pipe a run from `a` ends on: one of its own system, or one it may
/// join (the circulation the hot water), the nearer to the click; never
/// the point the run comes from (George 2026-12-02: a circulation run
/// from its old end to the hot water 10 cm away took that end, not the
/// hot water, and stayed open).
fn end_node(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    a: DVec2,
    draft: &PipeDraft,
) -> Option<PipeNode> {
    // the height the pipe arrives at: a drain's after its fall, so the
    // tee on a stack is where the branch reaches it, not a sliver of
    // pipe up or down at the stack (George 2026-12-04)
    let arrive = |q: DVec2| draft.pipe(level, a, q).end.z;
    let z = arrive(p);
    let z = pipe_node_picking(model, level, p, z, Some(&draft.system), draft.riser_pick)
        .map_or(z, |n| arrive(n.at.truncate()));
    let away = |n: &PipeNode| n.at.truncate().distance(a) > 0.01;
    let own =
        pipe_node_picking(model, level, p, z, Some(&draft.system), draft.riser_pick).filter(away);
    let other = joins_onto(&draft.system)
        .and_then(|o| pipe_node_picking(model, level, p, z, Some(o), draft.riser_pick))
        .filter(away);
    match (own, other) {
        (Some(x), Some(y)) => {
            if y.at.truncate().distance(p) <= x.at.truncate().distance(p) {
                Some(y)
            } else {
                Some(x)
            }
        }
        (x, y) => x.or(y),
    }
}

/// Where a drain run begun at `at` on a drain of `system` already drawn
/// goes: against the flow (true) from a tee in a pipe or a stack, or from
/// the upper end of a pipe, to a fixture higher up; with it (false) on
/// from the lower end of a pipe, a stack's foot or a branch's end left
/// open, falling on to the sewer.
fn drain_goes_up(model: &creabim_core::Model, level: ElementId, at: DVec3, system: &str) -> bool {
    let mut at_end = false;
    for e in model.iter() {
        let ElementKind::Pipe(q) = &e.kind else {
            continue;
        };
        if q.system != system || creabim_core::mep::is_ufh(e) {
            continue;
        }
        // another level's pipes in this level's heights (a stack drawn on
        // the storey above, its foot under this one's floor)
        let up = DVec3::Z * level_lift(model, q.level, level);
        let (a, b) = (q.start + up, q.end + up);
        for (end, other) in [(a, b), (b, a)] {
            if end.distance(at) < 0.003 {
                at_end = true;
                // the pipe leaves this point level or falling: the point is
                // upstream of it, the run feeds it from higher up
                if other.z <= end.z + 1e-4 {
                    return true;
                }
            }
        }
    }
    !at_end
}

/// Does `at` lie inside a pipe of `system` (not at one of its ends), so a
/// run begun there tees into it?
fn split_point(model: &creabim_core::Model, level: ElementId, at: DVec3, system: &str) -> bool {
    model.iter().any(|e| match &e.kind {
        ElementKind::Pipe(q) if q.system == system => {
            let Some(up) = lift_into(model, q, level) else {
                return false;
            };
            let at = at - DVec3::Z * up;
            let run = q.end - q.start;
            let len2 = run.length_squared();
            if len2 < 1e-9 {
                return false;
            }
            let s = (at - q.start).dot(run) / len2;
            let len = len2.sqrt();
            s * len > 0.01 && (1.0 - s) * len > 0.01 && (q.start + run * s).distance(at) <= 0.003
        }
        _ => false,
    })
}

/// Is a riser's end picked in the bar (not "at the run's height") and a
/// riser under the click? Then the riser is taken, not a fixture's
/// connection at its top.
fn picked_riser(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    draft: &PipeDraft,
) -> bool {
    draft.riser_pick != RiserPick::Auto && stack_at(model, level, p, None).is_some()
}

/// The vertical pipes standing on one point in plan, one over another,
/// in the heights of the level drawn on.
pub struct Stack {
    pub at: DVec2,
    pub lo: f64,
    pub hi: f64,
    pub pieces: Vec<Pipe>,
}

/// How much higher a pipe of another level stands in `level`'s heights,
/// where it runs in `level`'s storey (between its floor and its top): 0
/// for `level`'s own; None for one elsewhere (George 2026-12-12: from K3's
/// foot drawn on the foundations the run would not join the KG drawn on
/// the ground floor at −0,60, inside the foundations' storey).
fn lift_into(model: &creabim_core::Model, q: &Pipe, level: ElementId) -> Option<f64> {
    if q.level == level {
        return Some(0.0);
    }
    let (floor, top) = model
        .level(level)
        .map(|l| (l.elevation, l.elevation + l.height))?;
    let up = level_lift(model, q.level, level);
    let (lo, hi) = (q.start.z.min(q.end.z) + up, q.start.z.max(q.end.z) + up);
    (hi + floor >= floor - 1e-6 && lo + floor <= top + 1e-6).then_some(up)
}

/// How much higher level `of`'s heights stand than level `on`'s, m.
fn level_lift(model: &creabim_core::Model, of: ElementId, on: ElementId) -> f64 {
    let elev = |l| model.level(l).map_or(0.0, |l| l.elevation);
    elev(of) - elev(on)
}

/// The vertical pipes nearest `p` in plan within reach (of `system`,
/// where one is given), as one stack from its lowest end to its highest,
/// in `level`'s heights: those of `level` and those of other levels that
/// reach into its storey (George 2026-12-11: K2 drawn on the ground
/// floor down to −0,60 under it, and the drain under the foundations
/// drawn on their level could not start at its foot).
pub fn stack_at(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    system: Option<&str>,
) -> Option<Stack> {
    let (floor, top) = model
        .level(level)
        .map_or((0.0, f64::MAX), |l| (l.elevation, l.elevation + l.height));
    let upright: Vec<Pipe> = model
        .iter()
        .filter(|e| !creabim_core::mep::is_ufh(e))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(q)
                if system.is_none_or(|s| s == q.system)
                    && q.start.truncate().distance(q.end.truncate()) < 1e-6
                    && q.start.truncate().distance(p) <= PIPE_REACH =>
            {
                if q.level == level {
                    return Some(q.clone());
                }
                // another level's, where it reaches into this storey
                let up = level_lift(model, q.level, level);
                let (lo, hi) = (q.start.z.min(q.end.z) + up, q.start.z.max(q.end.z) + up);
                if hi + floor < floor - 1e-6 || lo + floor > top + 1e-6 {
                    return None;
                }
                let mut c = q.clone();
                c.start.z += up;
                c.end.z += up;
                c.level = level;
                Some(c)
            }
            _ => None,
        })
        .collect();
    let at = upright
        .iter()
        .map(|q| q.start.truncate())
        .min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))?;
    let pieces: Vec<Pipe> = upright
        .into_iter()
        .filter(|q| q.start.truncate().distance(at) < 0.002)
        .collect();
    let lo = pieces
        .iter()
        .map(|q| q.start.z.min(q.end.z))
        .fold(f64::MAX, f64::min);
    let hi = pieces
        .iter()
        .map(|q| q.start.z.max(q.end.z))
        .fold(f64::MIN, f64::max);
    Some(Stack { at, lo, hi, pieces })
}

/// What the Pipe tool shows by the pointer over a riser: the riser's
/// heights and the point a click takes on it, before the click
/// (George 2026-11-30): "Stúpačka Z -0,250 … 1,900 → dole Z -0,250".
pub fn hover_text(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    draft: &PipeDraft,
    drawing: bool,
) -> Option<String> {
    let num = |v: f64| crate::i18n::num(v, 3);
    // a fixture's or device's connection right under the pointer: its
    // medium, size and height, the height the pipe ends or starts at
    // only the run's own system's: a click takes no other (George
    // 2026-12-04)
    let conn = connector_at(model, level, p, Some(draft.system.as_str()))
        .filter(|c| c.kind.code() == draft.system)
        .filter(|c| c.at.truncate().distance(p) <= CONNECTOR_REACH);
    if let Some(c) = conn {
        let dn = if c.dn > 0.0 {
            format!(" DN {:.0}", c.dn)
        } else {
            String::new()
        };
        return Some(format!(
            "{} {}{dn}  Z {}",
            crate::i18n::tr("Outlet"),
            c.kind.code(),
            num(c.at.z)
        ));
    }
    let st = stack_at(model, level, p, Some(draft.system.as_str()))?;
    let (lo, hi) = (st.lo, st.hi);
    let z = if drawing { draft.z_now() } else { draft.height };
    let (h, tee) = draft.riser_pick.height(lo, hi, z);
    let what = if tee {
        crate::i18n::tr("tee at")
    } else if (h - lo).abs() < 1e-6 {
        crate::i18n::tr("bottom end")
    } else {
        crate::i18n::tr("top end")
    };
    Some(format!(
        "{} Z {} … {}:  {} Z {}",
        crate::i18n::tr("Riser"),
        num(lo),
        num(hi),
        what,
        num(h)
    ))
}

/// Splits the pipe of `level` whose axis passes through `at` (not at its
/// ends) into two there, so that a run joined to its middle meets it at
/// a node and the tee or branch is found and drawn. Valves keep their
/// place, on whichever part they fall.
pub fn split_at(
    model: &creabim_core::Model,
    mut tx: Transaction,
    level: ElementId,
    at: DVec3,
    system: &str,
) -> Transaction {
    for e in model.iter() {
        let ElementKind::Pipe(q) = &e.kind else {
            continue;
        };
        // only a pipe the run may join: a sewer pipe begun on a water
        // pipe's line is not teed into it (George 2026-12-04)
        if !may_join(system, &q.system) {
            continue;
        }
        // the underfloor heating's own pipes are its design's: never cut
        // (George 2026-12-02: a cut piece lost its design mark, stayed
        // when the design laid the pipe anew, and the heating calc
        // reported it as not joined to the network)
        if creabim_core::mep::is_ufh(e) {
            continue;
        }
        // another level's pipe where it is upright (a stack drawn on the
        // storey above, reaching down) or runs in this storey: in its own
        // heights
        let upright = q.start.truncate().distance(q.end.truncate()) < 1e-6;
        if !upright && lift_into(model, q, level).is_none() {
            continue;
        }
        let at = at - DVec3::Z * level_lift(model, q.level, level);
        let run = q.end - q.start;
        let len2 = run.length_squared();
        if len2 < 1e-9 {
            continue;
        }
        let s = (at - q.start).dot(run) / len2;
        let len = len2.sqrt();
        // well inside it: not within 1 cm of an end
        if s * len < 0.01 || (1.0 - s) * len < 0.01 {
            continue;
        }
        if (q.start + run * s).distance(at) > 0.003 {
            continue;
        }
        let (first, second, valves) = halves(model, e, s, at);
        tx = tx.replace(e.clone(), first).insert(second);
        for (o, n) in valves {
            tx = tx.replace(o, n);
        }
        return tx;
    }
    tx
}

/// A drain stack's upright pieces one over the other a little apart
/// round `at` (level heights), with nothing between them there: closed at
/// `at`, the piece under it reaching up and the one over it down to it,
/// so a pipe joined there meets the stack at one node and its branch is
/// made (George 2026-12-11: his branch reached K2 at +0,069, between its
/// pieces ending at +0,047 and starting at +0,086, and stayed unjoined).
/// Returns whether it closed one.
pub fn close_stack_gap(
    model: &creabim_core::Model,
    mut tx: Transaction,
    level: ElementId,
    at: DVec3,
    system: &str,
) -> (Transaction, bool) {
    let gap = creabim_services::model::STACK_GAP;
    // its pieces on any level, in `level`'s heights by `up_of`
    let pieces: Vec<(&Element, &Pipe)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(q)
                if q.system == system
                    && creabim_services::fittings::is_drain(q.kind())
                    && q.start.truncate().distance(q.end.truncate()) < 1e-6
                    && q.start.truncate().distance(at.truncate()) < 0.005 =>
            {
                Some((e, q))
            }
            _ => None,
        })
        .collect();
    let up_of = |q: &Pipe| level_lift(model, q.level, level);
    let span = |q: &Pipe| {
        let up = up_of(q);
        (q.start.z.min(q.end.z) + up, q.start.z.max(q.end.z) + up)
    };
    if pieces.iter().any(|(_, q)| {
        let (lo, hi) = span(q);
        at.z >= lo - 1e-3 && at.z <= hi + 1e-3
    }) {
        return (tx, false);
    }
    let below = pieces
        .iter()
        .filter(|(_, q)| span(q).1 < at.z && at.z - span(q).1 <= gap)
        .max_by(|a, b| span(a.1).1.total_cmp(&span(b.1).1));
    let above = pieces
        .iter()
        .filter(|(_, q)| span(q).0 > at.z && span(q).0 - at.z <= gap)
        .min_by(|a, b| span(a.1).0.total_cmp(&span(b.1).0));
    if below.is_none() && above.is_none() {
        return (tx, false);
    }
    for (piece, top) in [(below, true), (above, false)] {
        let Some((e, q)) = piece else {
            continue;
        };
        let mut after = (*e).clone();
        let z = at.z - up_of(q);
        if let ElementKind::Pipe(n) = &mut after.kind {
            // its top end (the piece under) or its foot (the one over)
            let start_is = if top {
                q.start.z >= q.end.z
            } else {
                q.start.z <= q.end.z
            };
            if start_is {
                n.start.z = z;
            } else {
                n.end.z = z;
            }
        }
        tx = tx.replace((*e).clone(), after);
    }
    (tx, true)
}

/// A pipe's end let go by its grip (`start` its start) onto another pipe
/// of a system it may join: brought onto it and joined there (George
/// 2026-12-11: "keď ho k niečomu dopnem, musí sa tiež vytvoriť spoj"),
/// as the Pipe tool joins a run's end. A stack within reach in plan takes
/// it at its own height (a drain keeps the fall it was dragged with), the
/// stack's pieces closed round it where they stand a little apart;
/// another pipe's end, else its axis, within reach takes it at that
/// point, the pipe split there for the tee; where that point is lower, a
/// vertical piece drops to it, where higher (water would climb) the
/// pipe's end goes up to it. None where the end is joined already or
/// nothing is within reach.
pub fn join_dropped_end(
    model: &creabim_core::Model,
    id: ElementId,
    start: bool,
) -> Option<Transaction> {
    let e = model.get(id)?;
    let ElementKind::Pipe(p) = &e.kind else {
        return None;
    };
    if p.start.truncate().distance(p.end.truncate()) < 1e-6 || creabim_core::mep::is_ufh(e) {
        return None;
    }
    let (end, other) = if start {
        (p.start, p.end)
    } else {
        (p.end, p.start)
    };
    // the other pipes it may join on its level
    let others: Vec<(&Element, &Pipe)> = model
        .iter()
        .filter(|x| x.id != id && !creabim_core::mep::is_ufh(x))
        .filter_map(|x| match &x.kind {
            ElementKind::Pipe(q) if q.level == p.level && may_join(&p.system, &q.system) => {
                Some((x, q))
            }
            _ => None,
        })
        .collect();
    // joined already: another pipe's end there, or its axis through it
    let joined = others.iter().any(|(_, q)| {
        if q.start.distance(end) < 0.003 || q.end.distance(end) < 0.003 {
            return true;
        }
        let run = q.end - q.start;
        let l2 = run.length_squared();
        l2 > 1e-9 && {
            let s = ((end - q.start).dot(run) / l2).clamp(0.0, 1.0);
            (q.start + run * s).distance(end) < 0.003
        }
    });
    if joined {
        return None;
    }
    let drain = creabim_services::fittings::is_drain(p.kind());
    let plan = end.truncate();
    // a stack in reach: at the end's own height on it
    let target: Option<DVec3> = match stack_at(model, p.level, plan, Some(&p.system))
        .filter(|st| st.at.distance(plan) <= PIPE_REACH && st.at.distance(other.truncate()) > 0.01)
    {
        Some(st) => {
            let gap = creabim_services::model::STACK_GAP;
            let z = end.z.clamp(st.lo - gap, st.hi + gap);
            Some(st.at.extend(z))
        }
        None => {
            // another pipe's end first, then its axis
            let mut best: Option<(bool, f64, DVec3)> = None;
            for (_, q) in &others {
                let (a, b) = (q.start.truncate(), q.end.truncate());
                if a.distance(b) < 1e-6 {
                    continue;
                }
                let mut offer = |is_end: bool, at: DVec3| {
                    let d = at.truncate().distance(plan);
                    if d > PIPE_REACH || at.truncate().distance(other.truncate()) < 0.01 {
                        return;
                    }
                    let key = (!is_end, d);
                    if best.is_none_or(|b| (!b.0, b.1) > key) {
                        best = Some((is_end, d, at));
                    }
                };
                offer(true, q.start);
                offer(true, q.end);
                let run = b - a;
                let t = ((plan - a).dot(run) / run.length_squared()).clamp(0.0, 1.0);
                offer(false, q.start + (q.end - q.start) * t);
            }
            best.map(|b| b.2)
        }
    };
    let at = target?;
    let mut after = e.clone();
    let mut tx = Transaction::new("Join pipe");
    let mut drop_to: Option<f64> = None;
    if let ElementKind::Pipe(n) = &mut after.kind {
        let z = if at.z > end.z + 0.001 && drain {
            // a drain never climbs into what it joins: its end up to it
            at.z
        } else {
            if (at.z - end.z).abs() > 0.001 {
                drop_to = Some(at.z);
            }
            end.z
        };
        let new = at.truncate().extend(z);
        if start {
            n.start = new;
        } else {
            n.end = new;
        }
    }
    let new_end = match &after.kind {
        ElementKind::Pipe(n) => {
            if start {
                n.start
            } else {
                n.end
            }
        }
        _ => end,
    };
    tx = tx.replace(e.clone(), after.clone());
    if let Some(z) = drop_to {
        // a vertical piece from its end to the point it joins
        let mut riser = p.clone();
        riser.start = new_end;
        riser.end = new_end.truncate().extend(z);
        riser.mark = None;
        riser.marks = Vec::new();
        tx = tx.insert(Element::new(e.name.clone(), ElementKind::Pipe(riser)));
    }
    let (t, closed) = close_stack_gap(model, tx, p.level, at, &p.system);
    tx = t;
    if !closed {
        tx = split_at(model, tx, p.level, at, &p.system);
    }
    Some(tx)
}

/// The pipe `e` cut in two at `at`, `s` of the way along it: itself up
/// to there and a new one on from there, with its valves moved onto the
/// part they fall on (as (before, after)).
pub fn halves(
    model: &creabim_core::Model,
    e: &Element,
    s: f64,
    at: DVec3,
) -> (Element, Element, Vec<(Element, Element)>) {
    let ElementKind::Pipe(q) = &e.kind else {
        return (e.clone(), e.clone(), vec![]);
    };
    let mut first = e.clone();
    let mut second = Element::new(e.name.clone(), ElementKind::Pipe(q.clone()));
    // the cut-off part is of where the pipe came from too
    second.source = e.source.clone();
    if let (ElementKind::Pipe(a), ElementKind::Pipe(b)) = (&mut first.kind, &mut second.kind) {
        a.end = at;
        b.start = at;
        // fittings chosen by hand stay at the ends they are at
        a.fits.retain(|f| !f.end);
        b.fits.retain(|f| f.end);
    }
    let second_id = second.id;
    let mut valves = vec![];
    for v in model.iter() {
        let ElementKind::Valve(x) = &v.kind else {
            continue;
        };
        if x.pipe != e.id {
            continue;
        }
        let mut n = v.clone();
        if let ElementKind::Valve(y) = &mut n.kind {
            if x.t <= s {
                y.t = x.t / s;
            } else {
                y.pipe = second_id;
                y.t = (x.t - s) / (1.0 - s);
            }
        }
        valves.push((v.clone(), n));
    }
    (first, second, valves)
}

pub(crate) fn insert(tx: Transaction, pipe: Pipe) -> (Transaction, ElementId) {
    let name = auto_name(&pipe);
    let e = Element::new(name, ElementKind::Pipe(pipe));
    let id = e.id;
    (tx.insert(e), id)
}

/// A click with the Pipe tool on `level`: the first starts a run, each
/// next one draws a pipe to it and goes on from there. A run started at
/// a fixture's connector or on a pipe takes its system and height; one
/// ended at a connector or on a pipe of its system drops or rises to it
/// there, and ends. A height set in the bar while a run is drawn makes
/// the next click rise or drop to it first; a click on the run's own
/// last point draws that riser alone.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut crate::planview::PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    if state.members.pipe.mode == crate::pipeedit::PipeMode::Riser {
        state.pending = None;
        let draft = &mut state.members.pipe;
        let at = riser_place(doc.model(), level, p, draft);
        draft.riser_ask = Some(RiserAsk {
            level,
            at,
            shown: 0,
            storeys: None,
        });
        return Ok(());
    }
    if state.members.pipe.mode != crate::pipeedit::PipeMode::Draw {
        state.pending = None;
        return crate::pipeedit::click(
            doc,
            level,
            p,
            &mut state.members.pipe,
            &mut state.status,
            selection,
        );
    }
    let system = state.members.pipe.system.clone();
    let conn = connector_at(doc.model(), level, p, Some(&system));
    let draft = &mut state.members.pipe;
    match state.pending {
        None => {
            draft.last_z = None;
            draft.height_set = false;
            draft.terminal_at = None;
            draft.upstream = false;
            let mut p = p;
            // a connector only clicked on its fixture gives way to a pipe
            // the click is on
            // and to a riser's end picked in the bar
            // and a connector of another system to a pipe of the run's own
            // nearer the click (George 2026-12-02: his circulation's end
            // lies 4 cm from a basin's hot water outlet; going on from it
            // drew hot water)
            // and only an outlet of the run's own system: the system in
            // the bar never changes by a click (George 2026-12-04: a sewer
            // run begun by a basin's water outlet turned into water)
            let auto = draft.auto_connect;
            let conn = conn.filter(|c| {
                auto && c.kind.code() == draft.system
                    && (c.at.truncate().distance(p) <= CONNECTOR_REACH
                        || start_node(doc.model(), level, p, draft).is_none())
                    && !picked_riser(doc.model(), level, p, draft)
            });
            let node = start_node(doc.model(), level, p, draft).filter(|_| auto);
            if let Some(c) = conn {
                draft.last_z = Some(c.at.z);
                // the pipe as big as the fixture's connection
                if c.dn > 0.0 && draft.inherit_size {
                    draft.nominal_mm = c.dn;
                    draft.duct_h = None;
                }
                // not taking its height: up or down to the Height set there
                draft.height_set = !draft.inherit_height;
                p = c.at.truncate();
            } else if let Some(n) = node {
                // going on from a pipe of its own system: as it is, at
                // its height (from the one it joins only at its height)
                // a drain begun by a tee in a stack or pipe goes up to a
                // fixture against the flow, in the size set in the bar (the
                // branch, smaller than the stack); one going on from a
                // pipe's lower end falls on in its size
                let up = draft.falls()
                    && n.system == draft.system
                    && drain_goes_up(doc.model(), level, n.at, &draft.system);
                draft.upstream = up;
                let tee = up && split_point(doc.model(), level, n.at, &draft.system);
                if n.system == draft.system && !tee && draft.inherit_size {
                    draft.pipe_type = n.pipe_type.clone();
                    draft.nominal_mm = n.nominal_mm;
                    draft.duct_h = n.height_mm;
                }
                draft.last_z = Some(n.at.z);
                // from a terminal's duct end: on at the height set
                draft.height_set =
                    (draft.is_air() && terminal_end(doc.model(), n.at)) || !draft.inherit_height;
                p = n.at.truncate();
            } else if draft.is_air() && draft.terminal_start {
                // on nothing: a terminal under the ceiling there, the
                // run then rising or dropping to the height set
                let floor = doc.model().level(level).map_or(0.0, |l| l.elevation);
                let z = creabim_core::objects::ceiling_at(doc.model(), level, p) - floor;
                draft.last_z = Some(z);
                draft.height_set = true;
                draft.terminal_at = Some(p);
            }
            // started on nothing: at the height set, so a height changed
            // now rises or drops right here first
            if draft.last_z.is_none() {
                draft.last_z = Some(draft.height);
            }
            state.pending = Some(p);
            state.status = Some(format!(
                "Z {} m. {}",
                crate::i18n::num(draft.z_now(), 3),
                crate::i18n::tr(
                    "Click where the pipe goes; change Height in the bar to rise or drop here. Esc or right-click ends."
                )
            ));
            Ok(())
        }
        Some(a) => {
            let mut tx = Transaction::new("Draw pipe");
            let mut last = None;
            // the height was changed: rise or drop to it where the run is
            let mut first = None;
            if let Some((z0, z1)) = draft.rise() {
                let (t, id) = insert(tx, draft.riser(level, a, z0, z1));
                tx = t;
                last = Some(id);
                first = Some(id);
                draft.last_z = Some(z1);
            }
            draft.height_set = false;
            // the run began at a terminal under the ceiling: it sits on
            // the start of the first duct, held there
            let terminal = draft.terminal_at.take().map(|_| {
                let code = if draft.kind() == SystemKind::AirSupply {
                    "vyustP"
                } else {
                    "vyustO"
                };
                let name = creabim_core::mep::valve_kind(code).map_or(code, |k| k.name);
                (code, crate::i18n::tr(name))
            });
            if a.distance(p) <= 0.01 {
                // on the run's own point: the riser alone
                let Some(id) = last else {
                    return Ok(());
                };
                if let Some((code, name)) = terminal {
                    let mut v = creabim_core::mep::Valve::new(id, 0.0, code);
                    v.under_ceiling = true;
                    tx = tx.insert(Element::new(name, ElementKind::Valve(v)));
                }
                selection.only(id);
                state.status = Some(format!("Z {} m", crate::i18n::num(draft.z_now(), 3)));
                return doc.commit(tx);
            }
            let node = end_node(doc.model(), level, p, a, draft)
                .map(|n| n.at)
                .filter(|_| draft.auto_connect);
            // a connector only clicked on its fixture, not at it, gives way
            // to a pipe the click is on: a drop under a basin joined to the
            // pipe in the floor under it must not climb back to the basin
            // (George 2026-11-30)
            let conn = conn.filter(|c| {
                draft.auto_connect
                    && c.kind.code() == draft.system
                    && (c.at.truncate().distance(p) <= CONNECTOR_REACH || node.is_none())
                    && c.at.truncate().distance(a) > 0.01
                    && !picked_riser(doc.model(), level, p, draft)
            });
            // what the run ends on: a connector, else a pipe of its system
            // or one it joins (not the pipe it has just come from)
            let join: Option<DVec3> = conn.map(|c| c.at).or(node);
            let b = join.map_or(p, |at| at.truncate());
            let mut pipe = draft.pipe(level, a, b);
            // Change slope: the last pipe runs straight to the height there
            if let (Some(at), OffsetJoin::ChangeSlope) = (join, draft.offset_join) {
                if a.distance(b) > 0.01 {
                    pipe.end.z = at.z;
                }
            }
            // a drain never climbs where it joins (George 2026-12-10, a
            // stub "akoby stupacka" on a tee): a vertical piece that would
            // take the water up, the run arriving under the pipe it ends
            // on (or, drawn against the flow, over it), is left out and
            // the last pipe sloped straight to it
            if let Some(at) = join {
                let climbs = if draft.upstream {
                    at.z < pipe.end.z - 0.001
                } else {
                    at.z > pipe.end.z + 0.001
                };
                if climbs
                    && a.distance(b) > 0.01
                    && creabim_services::fittings::is_drain(pipe.kind())
                {
                    pipe.end.z = at.z;
                }
            }
            // started or ended on the middle of a pipe: that pipe is
            // split there, so the branch meets it at a fitting
            let (t, _) = close_stack_gap(doc.model(), tx, level, pipe.start, &draft.system);
            tx = split_at(doc.model(), t, level, pipe.start, &draft.system);
            if let Some(at) = join {
                // on a stack between its pieces a little apart: they are
                // closed there, else the pipe is split for the tee
                let (t, closed) = close_stack_gap(doc.model(), tx, level, at, &draft.system);
                tx = t;
                if !closed {
                    tx = split_at(doc.model(), tx, level, at, &draft.system);
                }
            }
            let end = pipe.end;
            let (t, id) = insert(tx, pipe);
            tx = t;
            last = Some(id);
            if let Some((code, name)) = terminal {
                let mut v = creabim_core::mep::Valve::new(first.unwrap_or(id), 0.0, code);
                v.under_ceiling = true;
                tx = tx.insert(Element::new(name, ElementKind::Valve(v)));
            }
            draft.last_z = Some(end.z);
            if let Some(at) = join {
                // any step in height gets its vertical piece: a 1 cm one
                // left out kept the circulation off the hot water's bend
                if (at.z - end.z).abs() > 0.001 {
                    let (t, id) = insert(tx, draft.riser(level, b, end.z, at.z));
                    tx = t;
                    last = Some(id);
                }
                // joined: the run ends there
                draft.last_z = None;
                state.pending = None;
            } else {
                state.pending = Some(b);
                state.status = Some(format!("Z {} m", crate::i18n::num(end.z, 3)));
            }
            if let Some(id) = last {
                selection.only(id);
            }
            doc.commit(tx)?;
            // a drain branch on a stack: put right there as picked in
            // the bar (George 2026-12-11: "nech to doriesi program")
            if draft.falls() && draft.auto_connect {
                if let Some(note) = crate::stackjoin::settle_in(doc, id, draft.stack_join) {
                    state.status = Some(note);
                }
            }
            Ok(())
        }
    }
}

/// The pipe the tool would draw from `a` to `b`, outlined while the next
/// point is chosen.
pub fn preview(
    painter: &egui::Painter,
    project: &dyn Fn(DVec3) -> Option<egui::Pos2>,
    draft: &PipeDraft,
    a: DVec3,
    b: DVec3,
) {
    if a.distance(b) < 1e-3 {
        return;
    }
    let p = draft.pipe(ElementId::new(), a.truncate(), b.truncate());
    let half = p.section_m().0.max(0.01) / 2.0;
    let n = (b - a).truncate().normalize_or_zero().perp() * half;
    let pts = [
        a.truncate() - n,
        b.truncate() - n,
        b.truncate() + n,
        a.truncate() + n,
        a.truncate() - n,
    ];
    let c = p.system_def().map_or(0x8c8c8c, |s| s.color);
    let color = egui::Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
    let scr: Option<Vec<egui::Pos2>> = pts.iter().map(|q| project(q.extend(a.z))).collect();
    if let Some(scr) = scr {
        painter.add(egui::Shape::line(scr, egui::Stroke::new(1.5, color)));
    }
    // the heights it runs at, beside the cursor: a riser first, then
    // the pipe's own (two where it falls)
    let num = |v: f64| crate::i18n::num(v, 3);
    let mut text = String::new();
    if let Some((z0, z1)) = draft.rise() {
        text = format!("↕ {} → {}   ", num(z0), num(z1));
    }
    if (p.start.z - p.end.z).abs() > 5e-4 {
        text += &format!(
            "Z {} → {} m   {} %",
            num(p.start.z),
            num(p.end.z),
            crate::i18n::num(draft.slope_pct, 2)
        );
    } else {
        text += &format!("Z {} m", num(p.start.z));
    }
    if let Some(at) = project(b.truncate().extend(a.z)) {
        let font = egui::FontId::proportional(12.0);
        let galley = painter.layout_no_wrap(text, font, egui::Color32::BLACK);
        // left of the cursor and under it: the snap's name, the length
        // along the run and the readout of length and angle are on its
        // right, and wrote over it there
        let pos = at + egui::vec2(-14.0 - galley.size().x, 30.0);
        let back = egui::Rect::from_min_size(pos, galley.size()).expand(3.0);
        painter.rect_filled(back, 3.0, egui::Color32::from_white_alpha(230));
        painter.galley(pos, galley, egui::Color32::BLACK);
    }
}

/// The Pipe tool's bar: its system, type, size and height.
pub fn tool_options(draft: &PipeDraft) -> Vec<serde_json::Value> {
    use serde_json::json;
    let sys = draft.system_def().map_or(draft.system.clone(), |s| {
        format!("{} – {}", s.code, crate::i18n::tr(s.name))
    });
    let mut out = vec![
        json!({
            "kind": "menu", "key": "pipe.mode", "label": "Do",
            "value": crate::i18n::tr(draft.mode.name()),
            "hint": "Draw new pipes; or offset part of a pipe drawn to the Height set (click the point, then the part that moves), with a vertical piece; or join two pipes where their lines meet (a corner or a tee, a vertical piece where heights differ). Sloped pipes keep their slope",
        }),
        json!({
            "kind": "menu", "key": "pipe.system", "label": "System", "value": sys, "icon": "pipe",
            "hint": "The system new pipes are in: cold and hot water, drainage, gas, heating, medical gases, ventilation",
        }),
        json!({
            "kind": "menu", "key": "pipe.type", "label": "Pipe type",
            "value": draft.pipe_type().map_or(draft.pipe_type.clone(), |t| t.name.clone()),
            "hint": "The pipe series, from PilonDesigner's catalogue: those for the system's medium",
        }),
        json!({
            "kind": "menu", "key": "pipe.size", "label": "Size", "value": draft.size_label(),
            "hint": "Size of new pipes",
        }),
        json!({
            "kind": "number", "key": "member.pipe_height", "label": "Height", "value": draft.rise().map_or(draft.z_now(), |r| r.1),
            "unit": "m", "step": 0.05, "min": -5.0, "max": 20.0,
            "hint": "Height of the pipe's axis above the floor (Z): where the run is now, also after it caught a connection's height. Changed while a run is drawn, the next click rises or drops to it where the run is; a click on the same point draws the riser alone",
        }),
        json!({
            "kind": "menu", "key": "pipe.riser", "label": "On a riser",
            "value": crate::i18n::tr(draft.riser_pick.name()),
            "hint": "Which point of a vertical pipe a click on it takes in plan, where its top and bottom are one point: at the run's height (a tee in its middle), its bottom end (to go on into the floor) or its top end. The height it takes is shown by the pointer",
        }),
        json!({
            "kind": "menu", "key": "pipe.slopedir", "label": "Slope",
            "value": crate::i18n::tr(draft.slope_dir.name()),
            "hint": "Which way new pipes slope, as in Revit: off (level), down or up along the run, by the per cent set beside it. Drains slope down by default",
        }),
        json!({
            "kind": "menu", "key": "pipe.offsetjoin", "label": "At another height",
            "value": crate::i18n::tr(draft.offset_join.name()),
            "hint": "Ending on a pipe or outlet at another height: a vertical piece where it meets it (the slope kept), or the last pipe sloped straight to it",
        }),
        json!({
            "kind": "menu", "key": "pipe.stackjoin", "label": "On a stack",
            "value": crate::i18n::tr(draft.stack_join.name()),
            "hint": "A drain branch ended on a stack is put right by the program: its own branch fitting, moved down (or up, where its pipe still falls) until it is the maker's laying lengths away from the other branches; or one double or corner branch fitting with the branch next to it, where the maker has one. The fittings come from the maker's catalogue",
        }),
        json!({
            "kind": "toggle", "id": "pipe.flag:inherit_height", "label": "Inherit height", "on": draft.inherit_height,
            "icon": "arrow-up-to-line",
            "hint": "A run begun on an outlet or a pipe takes its height; off, it rises or drops there to the Height set",
        }),
        json!({
            "kind": "toggle", "id": "pipe.flag:inherit_size", "label": "Inherit size", "on": draft.inherit_size,
            "icon": "diameter",
            "hint": "A run begun on an outlet or a pipe takes its size; off, the size set in the bar",
        }),
        json!({
            "kind": "toggle", "id": "pipe.flag:auto_connect", "label": "Connect automatically", "on": draft.auto_connect,
            "icon": "magnet",
            "hint": "Runs start and end joined to the outlet or pipe clicked; off, to draw beside another pipe without joining it",
        }),
    ];
    // joins to a stack: drains only
    if !draft.falls() {
        out.retain(|o| o["key"] != "pipe.stackjoin");
    }
    if draft.is_air() {
        out.push(json!({
            "kind": "toggle", "id": "reach:pipe_terminal", "label": "Terminal at the start", "on": draft.terminal_start,
            "icon": "fan",
            "hint": "A run started on nothing begins at a diffuser or valve under the ceiling there; the duct rises or drops from it to the Height set",
        }));
    }
    if draft.slope_dir != SlopeDir::Off {
        out.push(json!({
            "kind": "number", "key": "member.pipe_slope", "label": "Slope %", "value": draft.slope_pct,
            "unit": "%", "step": 0.5, "min": 0.0, "max": 100.0,
            "hint": "How much the drain falls along its run, in per cent: each pipe starts where the last one ended and falls on from there",
        }));
    }
    out
}

/// The items of the Pipe tool's menus, as (action, text, checked).
pub fn menu_items(draft: &PipeDraft, key: &str) -> Option<Vec<(String, String, bool)>> {
    Some(match key {
        "pipe.system" => systems()
            .iter()
            .map(|s| {
                (
                    format!("pipe.system:{}", s.code),
                    format!("{} – {}", s.code, crate::i18n::tr(s.name)),
                    s.code == draft.system,
                )
            })
            .collect(),
        "pipe.type" => pipe_types::for_medium(medium(draft.kind()))
            .map(|t| {
                (
                    format!("pipe.type:{}", t.id),
                    t.name.clone(),
                    t.id == draft.pipe_type,
                )
            })
            .collect(),
        "pipe.size" => draft
            .pipe_type()
            .map(|t| {
                // a rectangular duct: the sizes made, width × height
                if t.shape == Some(pipe_types::DuctShape::Rect) {
                    let h = draft.rect_h();
                    return creabim_services::ductsizing::RECT_SIZES
                        .iter()
                        .map(|&(w, hh)| {
                            (
                                format!("pipe.size:{w}x{hh}"),
                                t.size_label(w, Some(hh)),
                                (w - draft.nominal_mm).abs() < 0.5
                                    && h.is_some_and(|x| (x - hh).abs() < 0.5),
                            )
                        })
                        .collect();
                }
                t.sizes
                    .iter()
                    .map(|s| {
                        (
                            format!("pipe.size:{}", s.nominal_mm),
                            t.size_label(s.nominal_mm, None),
                            (s.nominal_mm - draft.nominal_mm).abs() < 1e-6,
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        "pipe.mode" => crate::pipeedit::PipeMode::ALL
            .iter()
            .map(|m| {
                (
                    format!("pipe.mode:{}", m.code()),
                    crate::i18n::tr(m.name()),
                    *m == draft.mode,
                )
            })
            .collect(),
        "pipe.slopedir" => SlopeDir::ALL
            .iter()
            .map(|d| {
                (
                    format!("pipe.slopedir:{}", d.code()),
                    crate::i18n::tr(d.name()),
                    *d == draft.slope_dir,
                )
            })
            .collect(),
        "pipe.offsetjoin" => OffsetJoin::ALL
            .iter()
            .map(|d| {
                (
                    format!("pipe.offsetjoin:{}", d.code()),
                    crate::i18n::tr(d.name()),
                    *d == draft.offset_join,
                )
            })
            .collect(),
        "pipe.stackjoin" => crate::stackjoin::StackJoin::ALL
            .iter()
            .map(|d| {
                (
                    format!("pipe.stackjoin:{}", d.code()),
                    crate::i18n::tr(d.name()),
                    *d == draft.stack_join,
                )
            })
            .collect(),
        "pipe.riser" => RiserPick::ALL
            .iter()
            .map(|r| {
                (
                    format!("pipe.riser:{}", r.code()),
                    crate::i18n::tr(r.name()),
                    *r == draft.riser_pick,
                )
            })
            .collect(),
        _ => return None,
    })
}

/// A pick from the Pipe tool's menus, or `pipe:<system>` from a tab: the
/// Pipe tool in that system. False for another action.
pub fn action(draft: &mut PipeDraft, head: &str, arg: &str) -> bool {
    match head {
        // a tab's riser button: the Pipe tool placing risers of the system
        "riser" => {
            let r = action(draft, "pipe", arg);
            draft.mode = crate::pipeedit::PipeMode::Riser;
            draft.edit_first = None;
            return r;
        }
        "pipe" | "pipe.system" => {
            if let Some(s) = creabim_core::mep::system(arg) {
                let (height, slope, dir) = (draft.height, draft.slope_pct, draft.slope_dir);
                let before = draft.clone();
                let mode = draft.mode;
                let same = draft.system == s.code;
                let keep_height = head == "pipe.system" && s.kind == draft.kind();
                *draft = PipeDraft::for_system(s);
                draft.keep_choices(&before);
                // a tab's pipe button starts drawing; the bar's system
                // keeps what the tool does
                if head == "pipe.system" {
                    draft.mode = mode;
                }
                if keep_height {
                    draft.height = height;
                }
                // the slope typed stays while the system does
                if same {
                    draft.slope_pct = slope;
                    draft.slope_dir = dir;
                }
            }
        }
        "pipe.type" => {
            if let Some(t) = pipe_types::by_id(arg) {
                let outer = draft
                    .pipe_type()
                    .and_then(|o| o.size(draft.nominal_mm))
                    .map_or(draft.nominal_mm, |s| s.outer_mm);
                draft.pipe_type = t.id.clone();
                if let Some(s) = t.closest_outer(outer) {
                    draft.nominal_mm = s.nominal_mm;
                }
                draft.duct_h = None;
                // a rectangular duct: the nearest width made
                if t.shape == Some(pipe_types::DuctShape::Rect) {
                    let w = draft.nominal_mm;
                    if let Some(&(ww, _)) = creabim_services::ductsizing::RECT_SIZES
                        .iter()
                        .filter(|s| s.1 > 50.0)
                        .min_by(|a, b| (a.0 - w).abs().total_cmp(&(b.0 - w).abs()))
                    {
                        draft.nominal_mm = ww;
                    }
                }
            }
            return true;
        }
        // a size or a type picked while a run is drawn: the run goes on
        // from where it is in the new size, a reducer where it changes
        // (George 2026-12-04: "potrebujem robiť pri kreslení aj zmeny
        // dimenzie"); the run ended there before, and going on from its
        // end took the old size back
        "pipe.size" => {
            // "w" or a rectangular duct's "wxh"
            let (w, h) = arg
                .split_once('x')
                .map_or((arg, None), |(w, h)| (w, Some(h)));
            if let Ok(v) = w.parse::<f64>() {
                draft.nominal_mm = v;
                draft.duct_h = h.and_then(|h| h.parse::<f64>().ok());
            }
            return true;
        }
        "pipe.mode" => {
            if let Some(m) = crate::pipeedit::PipeMode::ALL
                .iter()
                .find(|m| m.code() == arg)
            {
                draft.mode = *m;
                draft.edit_first = None;
            }
        }
        "pipe.slopedir" => {
            if let Some(d) = SlopeDir::ALL.iter().find(|d| d.code() == arg) {
                draft.slope_dir = *d;
            }
            return true;
        }
        "pipe.offsetjoin" => {
            if let Some(d) = OffsetJoin::ALL.iter().find(|d| d.code() == arg) {
                draft.offset_join = *d;
            }
            return true;
        }
        "pipe.stackjoin" => {
            if let Some(d) = crate::stackjoin::StackJoin::ALL
                .iter()
                .find(|d| d.code() == arg)
            {
                draft.stack_join = *d;
            }
            return true;
        }
        "pipe.flag" => {
            match arg {
                "inherit_height" => draft.inherit_height = !draft.inherit_height,
                "inherit_size" => draft.inherit_size = !draft.inherit_size,
                "auto_connect" => draft.auto_connect = !draft.auto_connect,
                _ => return false,
            }
            return true;
        }
        // the run being drawn goes on as it is
        "pipe.riser" => {
            if let Some(r) = RiserPick::ALL.iter().find(|r| r.code() == arg) {
                draft.riser_pick = *r;
            }
            return true;
        }
        _ => return false,
    }
    draft.last_z = None;
    draft.upstream = false;
    draft.height_set = false;
    true
}

/// Where a riser clicked at `p` on `level` stands: on a stack of its
/// system there (it goes on from it), else on the axis of a pipe of its
/// system under the click (a tee in it), else on an outlet of its system,
/// else where clicked. Never on another system (George 2026-12-04).
pub fn riser_place(
    model: &creabim_core::Model,
    level: ElementId,
    p: DVec2,
    draft: &PipeDraft,
) -> DVec2 {
    if let Some(st) = stack_at(model, level, p, Some(&draft.system)) {
        return st.at;
    }
    let own =
        crate::pipeedit::pipe_under(model, level, p, draft).and_then(|(e, at, _)| match &e.kind {
            ElementKind::Pipe(q) if q.system == draft.system => Some(at.truncate()),
            _ => None,
        });
    if let Some(at) = own {
        return at;
    }
    connector_at(model, level, p, Some(&draft.system))
        .filter(|c| c.kind.code() == draft.system && c.at.truncate().distance(p) <= PIPE_REACH)
        .map_or(p, |c| c.at.truncate())
}

/// The floor of `level`, m from ±0,000.
pub fn floor_of(model: &creabim_core::Model, level: ElementId) -> f64 {
    model.level(level).map_or(0.0, |l| l.elevation)
}

/// The height of the storey `level`: to the next floor above it, else its
/// own floor-to-floor height, m.
pub fn storey_height(model: &creabim_core::Model, level: ElementId) -> f64 {
    let floor = floor_of(model, level);
    model
        .levels()
        .map(|(_, l)| l.elevation)
        .filter(|z| *z > floor + 0.01)
        .fold(None, |a: Option<f64>, z| Some(a.map_or(z, |a| a.min(z))))
        .map_or_else(
            || model.level(level).map_or(3.0, |l| l.height),
            |z| z - floor,
        )
}

/// The pieces a riser from `lo` to `hi` (m from ±0,000) is drawn in: one a
/// storey, each on its storey's level with heights from that floor, so
/// each storey's plan joins its branches to it and every piece shares
/// the stack's mark. A storey's piece reaches down into the floor under
/// it as far as a ceiling below may ([`creabim_geom::mep::CEILING`]), as a
/// pipe in the floor stays that storey's. Placed from `clicked`, which
/// takes the piece of its own floor. Each as (level, bottom, top).
pub fn riser_pieces(
    model: &creabim_core::Model,
    clicked: ElementId,
    lo: f64,
    hi: f64,
) -> Vec<(ElementId, f64, f64)> {
    let dip = creabim_geom::mep::CEILING;
    let mut cuts: Vec<f64> = model
        .levels()
        .map(|(_, l)| l.elevation - dip)
        .filter(|z| *z > lo + 0.001 && *z < hi - 0.001)
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let mut bounds = vec![lo];
    bounds.extend(cuts);
    bounds.push(hi);
    let storeys = creabim_geom::mep::Storeys::new(model);
    let home = floor_of(model, clicked);
    let mut out: Vec<(ElementId, f64, f64)> = vec![];
    let pieces = bounds.windows(2).map(|w| {
        let mid = (w[0] + w[1]) / 2.0;
        let level = storeys.holding(mid + dip).unwrap_or(clicked);
        // the storey clicked in, where it shares that floor
        let level = if (floor_of(model, level) - home).abs() < 1e-6 {
            clicked
        } else {
            level
        };
        let floor = floor_of(model, level);
        (level, w[0] - floor, w[1] - floor)
    });
    // under the lowest floor it is still that storey's, one piece
    for (level, a, b) in pieces {
        match out.last_mut() {
            Some(last) if last.0 == level => last.2 = b,
            _ => out.push((level, a, b)),
        }
    }
    out
}

/// The parts of `lo`..`hi` (m from ±0,000) at `at` no riser of `system`
/// stands in yet: a riser placed on a stack lengthens it, not doubles it.
fn riser_gaps(
    model: &creabim_core::Model,
    at: DVec2,
    system: &str,
    lo: f64,
    hi: f64,
) -> Vec<(f64, f64)> {
    let mut taken: Vec<(f64, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(q)
                if q.system == system
                    && q.start.truncate().distance(q.end.truncate()) < 1e-6
                    && q.start.truncate().distance(at) < 0.002 =>
            {
                let f = floor_of(model, q.level);
                Some((f + q.start.z.min(q.end.z), f + q.start.z.max(q.end.z)))
            }
            _ => None,
        })
        .collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![];
    let mut from = lo;
    for (a, b) in taken {
        if b <= from + 0.001 {
            continue;
        }
        if a >= hi - 0.001 {
            break;
        }
        if a > from + 0.001 {
            out.push((from, a));
        }
        from = from.max(b);
    }
    if hi > from + 0.001 {
        out.push((from, hi));
    }
    out
}

/// A riser of the bar's system, type and size placed at `ask` from `lo` to
/// `hi` (m from ±0,000): one piece a storey ([`riser_pieces`]), cut where a
/// pipe of its system meets it (a tee, that pipe cut too where it passes
/// through), only where no riser of its system stands yet. What happened,
/// for the status line.
pub fn place_riser(
    doc: &mut Document,
    ask: &RiserAsk,
    draft: &PipeDraft,
    lo: f64,
    hi: f64,
    selection: &mut crate::selection::Selection,
) -> Result<String, ModelError> {
    let tr = crate::i18n::tr;
    let num = crate::i18n::num;
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    if hi - lo < 0.01 {
        return Ok(tr("The riser's top must be above its bottom.").to_string());
    }
    let model = doc.model();
    let at = ask.at;
    let gaps = riser_gaps(model, at, &draft.system, lo, hi);
    if gaps.is_empty() {
        return Ok(tr("A riser of this system already stands there over that height.").to_string());
    }
    // the pipes of its system it meets: their heights there, and those it
    // passes through the middle of to be cut for a tee
    let meets: Vec<(ElementId, f64)> = model
        .iter()
        .filter(|e| !creabim_core::mep::is_ufh(e))
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(q) if q.system == draft.system => {
                let (a, b) = (q.start.truncate(), q.end.truncate());
                let run = b - a;
                if run.length_squared() < 1e-9 {
                    return None;
                }
                let s = ((at - a).dot(run) / run.length_squared()).clamp(0.0, 1.0);
                ((a + run * s).distance(at) < 0.003).then(|| {
                    (
                        q.level,
                        floor_of(model, q.level) + q.start.z + (q.end.z - q.start.z) * s,
                    )
                })
            }
            _ => None,
        })
        .collect();
    let gravity = draft.kind().is_gravity();
    let mut tx = Transaction::new("Riser");
    let mut first = None;
    let mut storeys: Vec<String> = vec![];
    for (glo, ghi) in gaps {
        for (level, a, b) in riser_pieces(model, ask.level, glo, ghi) {
            let floor = floor_of(model, level);
            if let Some(name) = model.get(level).map(|e| e.name.clone()) {
                if !storeys.contains(&name) {
                    storeys.push(name);
                }
            }
            // a pipe of its system it meets is cut there for a tee (a
            // cross where it goes on through), and so is the riser
            let met: Vec<f64> = meets
                .iter()
                .filter(|(l, _)| *l == level)
                .map(|(_, z)| *z - floor)
                .filter(|z| *z > a - 0.001 && *z < b + 0.001)
                .collect();
            for z in &met {
                tx = split_at(model, tx, level, at.extend(*z), &draft.system);
            }
            let mut cuts: Vec<f64> = met
                .into_iter()
                .filter(|z| *z > a + 0.01 && *z < b - 0.01)
                .collect();
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|x, y| (*x - *y).abs() < 0.001);
            let mut ends = vec![a];
            ends.extend(cuts);
            ends.push(b);
            for w in ends.windows(2) {
                // drains go down the stack: from its top to its foot
                let (z0, z1) = if gravity { (w[1], w[0]) } else { (w[0], w[1]) };
                let (t, id) = insert(tx, draft.riser(level, at, z0, z1));
                tx = t;
                first.get_or_insert(id);
            }
        }
    }
    doc.commit(tx)?;
    if let Some(id) = first {
        selection.only(id);
    }
    let model = doc.model();
    let mark = first
        .and_then(|id| match &model.get(id)?.kind {
            ElementKind::Pipe(q) => creabim_geom::mep::stack_mark(model, q),
            _ => None,
        })
        .map_or(String::new(), |m| format!(" {m}"));
    let z = |v: f64| {
        let t = num(v, 3);
        if v > 0.0005 {
            format!("+{t}")
        } else if v < -0.0005 {
            t
        } else {
            "±0,000".into()
        }
    };
    Ok(format!(
        "{}{mark} {} {} {} {} ({}). {}",
        tr("Riser"),
        draft.system,
        z(lo),
        tr("to"),
        z(hi),
        storeys.join(", "),
        tr("Click where the next one stands. Ctrl+Z undoes it.")
    ))
}

#[cfg(test)]
mod tool_tests {
    use super::*;

    /// George 2026-12-11: K2 drawn on the ground floor down under it
    /// could not be started at its foot from the floor below, a branch
    /// reaching it between its pieces 39 mm apart stayed unjoined, and a
    /// pipe's end dragged onto it did not join.
    #[test]
    fn a_stack_is_found_from_the_level_under_it_and_joined_between_its_pieces() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let mut levels: Vec<(ElementId, f64)> = doc
            .model()
            .levels()
            .map(|(e, l)| (e.id, l.elevation))
            .collect();
        levels.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (ground, first) = (levels[0].0, levels[1].0);
        let lift = levels[1].1 - levels[0].1;
        let mut d = PipeDraft::default();
        action(&mut d, "pipe", "K");
        let at = DVec2::new(2.0, 2.0);
        // on the upper level: a piece from 0,6 m under its floor to 0,047
        // and one from 0,086 up
        let lower = d.riser(first, at, -0.6, 0.047);
        let upper = d.riser(first, at, 0.086, 2.3);
        let (le, ue) = (
            Element::new("K", ElementKind::Pipe(lower)),
            Element::new("K", ElementKind::Pipe(upper)),
        );
        let (lid, uid) = (le.id, ue.id);
        // a branch lying on the upper level, its free end short of the stack
        let mut branch = d.pipe(first, DVec2::new(1.0, 2.0), DVec2::new(1.9, 2.0));
        branch.start.z = 0.1;
        branch.end.z = 0.07;
        let be = Element::new("K", ElementKind::Pipe(branch));
        let bid = be.id;
        doc.commit(Transaction::new("t").insert(le).insert(ue).insert(be))
            .unwrap();
        // from the level under: the stack and its foot in its heights
        let st = stack_at(doc.model(), ground, at, Some("K")).expect("stack");
        assert!((st.lo - (lift - 0.6)).abs() < 1e-9, "{}", st.lo);
        assert!(!drain_goes_up(doc.model(), ground, at.extend(st.lo), "K"));
        // the branch's end dragged onto the stack: brought onto it, the
        // pieces closed round it
        let mut moved = doc.model().get(bid).unwrap().clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.end = DVec3::new(2.0, 2.0, 0.066);
        }
        let before = doc.model().get(bid).unwrap().clone();
        doc.commit(Transaction::new("drag").replace(before, moved))
            .unwrap();
        let tx = join_dropped_end(doc.model(), bid, false).expect("joined");
        doc.commit(tx).unwrap();
        let z = |id| match &doc.model().get(id).unwrap().kind {
            ElementKind::Pipe(p) => (p.start.z.min(p.end.z), p.start.z.max(p.end.z)),
            _ => unreachable!(),
        };
        assert!((z(lid).1 - 0.066).abs() < 1e-9, "{:?}", z(lid));
        assert!((z(uid).0 - 0.066).abs() < 1e-9, "{:?}", z(uid));
        // joined now: nothing more to do
        assert!(join_dropped_end(doc.model(), bid, false).is_none());
    }

    /// George 2026-12-12: from K3's foot on the foundations the run would
    /// not join the KG drawn on the ground floor at −0,60 (inside the
    /// foundations' storey): another level's lying pipe in this storey is
    /// picked and teed into like this level's own.
    #[test]
    fn a_run_joins_a_lying_pipe_of_the_level_over_it_in_its_storey() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let mut levels: Vec<(ElementId, f64)> = doc
            .model()
            .levels()
            .map(|(e, l)| (e.id, l.elevation))
            .collect();
        levels.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (ground, first) = (levels[0].0, levels[1].0);
        let lift = levels[1].1 - levels[0].1;
        let mut d = PipeDraft::default();
        action(&mut d, "pipe", "K");
        let mut kg = d.pipe(first, DVec2::new(8.3, 0.76), DVec2::new(8.3, 5.96));
        kg.start.z = -0.601;
        kg.end.z = -0.705;
        let e = Element::new("K", ElementKind::Pipe(kg));
        let id = e.id;
        doc.commit(Transaction::new("t").insert(e)).unwrap();
        let at = DVec2::new(8.3, 4.767);
        let n = pipe_node_picking(
            doc.model(),
            ground,
            at,
            lift - 0.636,
            Some("K"),
            RiserPick::Auto,
        )
        .expect("the ground floor's KG picked from the foundations");
        let want = lift - 0.601 - 0.104 * (4.767 - 0.76) / 5.2;
        assert!(n.at.truncate().distance(at) < 1e-9);
        assert!((n.at.z - want).abs() < 1e-6, "{} vs {want}", n.at.z);
        let tx = split_at(doc.model(), Transaction::new("split"), ground, n.at, "K");
        doc.commit(tx).unwrap();
        let halves: Vec<&Pipe> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.system == "K" => Some(p),
                _ => None,
            })
            .collect();
        assert_eq!(halves.len(), 2, "teed into");
        assert!(halves.iter().all(|p| p.level == first));
        assert!(doc.model().get(id).is_some());
    }

    /// George 2026-12-12: a D50 drop drawn as KG 110 and changed to AS+
    /// 50 kept "K DN 100 (110)", and the drain calculation named it so.
    #[test]
    fn a_pipes_given_name_follows_its_size_and_type() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut d = PipeDraft::default();
        action(&mut d, "pipe", "K");
        let mut kg = d.riser(level, DVec2::new(1.0, 1.0), -0.6, 0.5);
        kg.pipe_type = "KG".into();
        set_size(&mut kg, pipe_types::by_id("KG").unwrap(), 100.0);
        let (tx, id) = insert(Transaction::new("t"), kg.clone());
        doc.commit(tx).unwrap();
        assert_eq!(doc.model().get(id).unwrap().name, "K DN 100 (110)");
        let mut m = doc.model().clone();
        // changed to AS+ 50: named anew with the edit
        let before = m.get(id).unwrap().clone();
        let mut after = before.clone();
        if let ElementKind::Pipe(p) = &mut after.kind {
            p.pipe_type = "WAS".into();
            set_size(p, pipe_types::by_id("WAS").unwrap(), 50.0);
        }
        let tx = Transaction::new("size").replace(before.clone(), after.clone());
        tx.apply(&mut m).unwrap();
        let names = rename_settle(&m, &tx);
        names.apply(&mut m).unwrap();
        assert_eq!(m.get(id).unwrap().name, "K 50x3");
        // a name typed by hand stays
        let typed = m.get(id).unwrap().clone();
        let mut own = typed.clone();
        own.name = "Prípojka práčky".into();
        Transaction::new("n")
            .replace(typed, own.clone())
            .apply(&mut m)
            .unwrap();
        let mut wider = own.clone();
        if let ElementKind::Pipe(p) = &mut wider.kind {
            set_size(p, pipe_types::by_id("WAS").unwrap(), 70.0);
        }
        let tx = Transaction::new("size").replace(own, wider);
        tx.apply(&mut m).unwrap();
        assert!(rename_settle(&m, &tx).ops.is_empty());
        // a file saved with the stale name: named anew on opening
        let mut stale = m.get(id).unwrap().clone();
        let old = stale.clone();
        stale.name = "K DN 100 (110)".into();
        Transaction::new("n")
            .replace(old, stale)
            .apply(&mut m)
            .unwrap();
        stale_names(&m).apply(&mut m).unwrap();
        assert_eq!(m.get(id).unwrap().name, "K 75x3,5");
    }

    #[test]
    fn a_riser_is_placed_one_piece_a_storey_with_its_mark() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let mut levels: Vec<(ElementId, f64)> = doc
            .model()
            .levels()
            .map(|(e, l)| (e.id, l.elevation))
            .collect();
        levels.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (ground, first) = (levels[0].0, levels[1].0);
        let mut sel = crate::selection::Selection::default();
        // a gas riser clicked in the upper storey, typed from ±0,000: from
        // under the ground floor up into the upper one
        let mut d = PipeDraft::default();
        assert!(action(&mut d, "riser", "ZP"));
        assert_eq!(d.mode, crate::pipeedit::PipeMode::Riser);
        let at = DVec2::new(2.0, 2.0);
        let ask = RiserAsk {
            level: first,
            at,
            shown: 0,
            storeys: None,
        };
        let msg = place_riser(&mut doc, &ask, &d, -0.5, 4.2, &mut sel).unwrap();
        assert!(msg.contains("P1"), "{msg}");
        let risers: Vec<Pipe> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.system == "ZP" => Some(p.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(risers.len(), 2, "one piece a storey");
        let low = risers.iter().find(|p| p.level == ground).unwrap();
        let high = risers.iter().find(|p| p.level == first).unwrap();
        // each storey's piece from as far under its floor as a ceiling
        // below may reach
        assert!((low.start.z + 0.5).abs() < 1e-9 && (low.end.z - 2.5).abs() < 1e-9);
        assert!((high.start.z + 0.5).abs() < 1e-9 && (high.end.z - 1.2).abs() < 1e-9);
        for p in &risers {
            assert_eq!(p.start.truncate(), at);
            assert_eq!(
                creabim_geom::mep::stack_mark(doc.model(), p).as_deref(),
                Some("P1")
            );
        }
        // placed again over it: only what is not there yet is added
        let msg = place_riser(&mut doc, &ask, &d, 3.0, 4.2, &mut sel).unwrap();
        assert!(msg.contains("already"), "{msg}");
        place_riser(&mut doc, &ask, &d, 3.5, 6.0, &mut sel).unwrap();
        let count = doc
            .model()
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Pipe(p) if p.system == "ZP"))
            .count();
        assert_eq!(count, 3, "only from +4,200 to +6,000 added");
        // a drain stack goes from its top down; one within a storey is no
        // stack and gets no mark
        let mut k = PipeDraft::default();
        action(&mut k, "riser", "K");
        let ask = RiserAsk {
            level: ground,
            at: DVec2::new(5.0, 2.0),
            shown: 0,
            storeys: None,
        };
        let msg = place_riser(&mut doc, &ask, &k, -0.3, 1.0, &mut sel).unwrap();
        assert!(!msg.contains("K1"), "{msg}");
        let k1 = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.system == "K" => Some(p.clone()),
                _ => None,
            })
            .unwrap();
        assert!(k1.start.z > k1.end.z, "down the stack");
        assert!(creabim_geom::mep::stack_mark(doc.model(), &k1).is_none());
    }

    #[test]
    fn a_riser_on_a_pipe_of_its_system_tees_into_it() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let mut levels: Vec<(ElementId, f64)> = doc
            .model()
            .levels()
            .map(|(e, l)| (e.id, l.elevation))
            .collect();
        levels.sort_by(|a, b| a.1.total_cmp(&b.1));
        let ground = levels[0].0;
        let mut d = PipeDraft::default();
        action(&mut d, "pipe", "UKP");
        let run = d.pipe(ground, DVec2::new(0.0, 1.0), DVec2::new(4.0, 1.0));
        let z = run.start.z;
        let (tx, _) = insert(Transaction::new("run"), run);
        doc.commit(tx).unwrap();
        action(&mut d, "riser", "UKP");
        let at = riser_place(doc.model(), ground, DVec2::new(2.0, 1.06), &d);
        assert!(
            (at - DVec2::new(2.0, 1.0)).length() < 1e-9,
            "on the pipe's axis"
        );
        let ask = RiserAsk {
            level: ground,
            at,
            shown: 0,
            storeys: None,
        };
        let mut sel = crate::selection::Selection::default();
        // from the run's height up: a tee
        place_riser(&mut doc, &ask, &d, z, 5.0, &mut sel).unwrap();
        let pipes: Vec<Pipe> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        // the run cut in two at the riser
        let level_runs = pipes.iter().filter(|p| !p.is_vertical()).count();
        assert_eq!(level_runs, 2);
        let fittings = creabim_services::fittings::derive(doc.model());
        use creabim_services::fittings::FittingKind as K;
        let here = |k: K| {
            fittings
                .iter()
                .any(|f| f.kind == k && (f.pos.truncate() - at).length() < 1e-6)
        };
        assert!(here(K::Tee));
        // on down through it to the floor: the riser cut there, a cross
        place_riser(&mut doc, &ask, &d, 0.0, 5.0, &mut sel).unwrap();
        let fittings = creabim_services::fittings::derive(doc.model());
        assert!(fittings
            .iter()
            .any(|f| f.kind == K::Cross && (f.pos.truncate() - at).length() < 1e-6));
    }

    #[test]
    fn a_drain_falls_by_the_slope_set_for_it() {
        let mut d = PipeDraft::for_system(creabim_core::mep::system("K").unwrap());
        assert!(d.falls() && d.slope_pct == 2.0);
        d.slope_pct = 3.5;
        let p = d.pipe(ElementId::new(), DVec2::ZERO, DVec2::new(4.0, 0.0));
        assert!((p.start.z - p.end.z - 0.14).abs() < 1e-9);
        // the bar offers the slope for drains only
        let has = |d: &PipeDraft| {
            tool_options(d)
                .iter()
                .any(|o| o["key"] == "member.pipe_slope")
        };
        assert!(has(&d));
        let w = PipeDraft::for_system(creabim_core::mep::system("SV").unwrap());
        assert!(!w.falls() && !has(&w));
        let p = w.pipe(ElementId::new(), DVec2::ZERO, DVec2::new(4.0, 0.0));
        assert_eq!(p.start.z, p.end.z);
    }

    #[test]
    fn a_drain_falls_along_its_run_and_goes_on_from_its_end() {
        let mut d = PipeDraft::default();
        assert!(action(&mut d, "pipe", "K"));
        assert_eq!((d.pipe_type.as_str(), d.nominal_mm), ("WSI", 100.0));
        let l = ElementId::new();
        let p = d.pipe(l, DVec2::ZERO, DVec2::new(5.0, 0.0));
        assert!((p.start.z + 0.25).abs() < 1e-9 && (p.end.z + 0.35).abs() < 1e-9);
        assert_eq!(p.outer_mm, 110.0);
        d.last_z = Some(p.end.z);
        let q = d.pipe(l, DVec2::new(5.0, 0.0), DVec2::new(5.0, 2.0));
        assert!((q.start.z - p.end.z).abs() < 1e-12);
    }

    #[test]
    fn a_rectangular_duct_is_drawn_in_the_sizes_made() {
        let mut d = PipeDraft::default();
        action(&mut d, "pipe.system", "VZP");
        action(&mut d, "pipe.type", "VZH");
        // width × height together, only the ones made
        let sizes = menu_items(&d, "pipe.size").unwrap();
        assert!(sizes
            .iter()
            .any(|(a, t, _)| a == "pipe.size:200x100" && t == "200×100"));
        assert!(!sizes.iter().any(|(_, t, _)| t == "350×175"));
        assert_eq!(sizes.iter().filter(|(.., on)| *on).count(), 1);
        action(&mut d, "pipe.size", "400x200");
        assert_eq!(d.size_label(), "400×200");
        let p = d.pipe(ElementId::new(), DVec2::ZERO, DVec2::new(2.0, 0.0));
        assert_eq!((p.nominal_mm, p.height_mm), (400.0, Some(200.0)));
        // a round one again has no height
        action(&mut d, "pipe.type", "VZK");
        assert_eq!(
            d.pipe(ElementId::new(), DVec2::ZERO, DVec2::X).height_mm,
            None
        );
    }

    #[test]
    fn the_bar_offers_the_systems_types_and_sizes() {
        let mut d = PipeDraft::default();
        let types = menu_items(&d, "pipe.type").unwrap();
        assert!(types.iter().any(|(a, _, on)| a == "pipe.type:HERZ" && *on));
        assert!(!types.iter().any(|(a, ..)| a == "pipe.type:PPHT"));
        action(&mut d, "pipe.type", "PPR");
        // the outside diameter kept: 20 for HERZ 20x2 → PPR 20
        assert_eq!(d.size_label(), "20x3,4");
        assert!(menu_items(&d, "pipe.size")
            .unwrap()
            .iter()
            .any(|(_, t, on)| t == "20x3,4" && *on));
        assert_eq!(
            menu_items(&d, "pipe.system").unwrap().len(),
            systems().len()
        );
    }

    #[test]
    fn a_run_from_a_basin_takes_its_system_and_ends_dropping_to_another() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let basin = creabim_core::catalogue::starter("starter/washbasin").unwrap();
        let mut place = |x: f64| {
            let (tx, _) =
                creabim_core::objects::place(doc.model(), &basin, level, DVec2::new(x, 3.0), 0.0);
            doc.commit(tx).unwrap();
        };
        place(1.0);
        place(4.0);
        let model = doc.model();
        let hot = |x: f64| {
            let c = connector_at(model, level, DVec2::new(x - 0.08, 2.98), None).unwrap();
            assert_eq!(c.kind, creabim_core::fixture::ConnKind::TV);
            c
        };
        let (a, b) = (hot(1.0), hot(4.0));
        // the tool on cold water, a click on the basin by its hot tap
        // takes its cold one (George 2026-11-23)
        let cold = connector_at(model, level, DVec2::new(1.0 - 0.08, 2.98), Some("SV")).unwrap();
        assert_eq!(cold.kind, creabim_core::fixture::ConnKind::SV);
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        assert!(action(&mut state.members.pipe, "pipe", "TV"));
        click(
            &mut doc,
            level,
            a.at.truncate() + DVec2::new(0.01, 0.0),
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert_eq!(state.members.pipe.system, "TV");
        assert_eq!(state.members.pipe.last_z, Some(a.at.z));
        let n = doc.model().len();
        click(&mut doc, level, DVec2::new(2.5, 2.0), &mut state, &mut sel).unwrap();
        // the last leg runs lower than the next tap, so it rises to it
        state.members.pipe.last_z = Some(0.3);
        click(&mut doc, level, b.at.truncate(), &mut state, &mut sel).unwrap();
        assert_eq!(doc.model().len(), n + 3, "two runs and a rise to the tap");
        assert!(state.pending.is_none(), "joining a fixture ends the run");
        let rise = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.is_vertical() => Some(p.clone()),
                _ => None,
            })
            .next()
            .unwrap();
        assert!((rise.end - b.at).length() < 1e-9);
    }

    #[test]
    fn a_duct_run_begins_at_a_terminal_under_the_ceiling_then_goes_at_its_height() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        assert!(action(&mut state.members.pipe, "pipe", "VZP"));
        state.members.pipe.height = 2.0;
        let at = DVec2::new(3.0, 3.0);
        let floor = doc.model().level(level).unwrap().elevation;
        let ceiling = creabim_core::objects::ceiling_at(doc.model(), level, at) - floor;
        click(&mut doc, level, at, &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(5.0, 3.0), &mut state, &mut sel).unwrap();
        let model = doc.model();
        let (v, riser) = model
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Valve(v) if v.is_air_terminal() => match model.get(v.pipe)?.kind {
                    ElementKind::Pipe(ref p) => Some((v.clone(), p.clone())),
                    _ => None,
                },
                _ => None,
            })
            .unwrap();
        assert!(v.under_ceiling && v.kind == "vyustP" && v.t == 0.0);
        // from the terminal at the ceiling down to the run's 2.0 m
        assert_eq!(riser.start, at.extend(ceiling));
        assert_eq!(riser.end, at.extend(2.0));
        assert!(model.iter().any(|e| matches!(&e.kind,
            ElementKind::Pipe(p) if p.end == DVec3::new(5.0, 3.0, 2.0) && p.start == at.extend(2.0))));
        assert!(creabim_core::mep::settle_under_ceiling(model).is_none());
    }

    #[test]
    fn a_height_set_in_a_run_rises_there_and_the_run_goes_on_at_it() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        assert!(action(&mut state.members.pipe, "pipe", "SV"));
        state.members.pipe.height = 0.3;
        let pipes = |doc: &Document| -> Vec<Pipe> {
            doc.model()
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Pipe(p) => Some(p.clone()),
                    _ => None,
                })
                .collect()
        };
        let n = pipes(&doc).len();
        click(&mut doc, level, DVec2::new(1.0, 1.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(3.0, 1.0), &mut state, &mut sel).unwrap();
        assert_eq!(pipes(&doc).len(), n + 1);
        // the height changed in the bar while the run is drawn
        crate::memberstool::set_option(&mut state, "member.pipe_height", 2.7);
        assert_eq!(state.members.pipe.rise(), Some((0.3, 2.7)));
        // a click on the run's own point: the riser alone
        click(&mut doc, level, DVec2::new(3.0, 1.0), &mut state, &mut sel).unwrap();
        let all = pipes(&doc);
        assert_eq!(all.len(), n + 2);
        let riser = all.iter().find(|p| p.is_vertical()).unwrap();
        assert_eq!(riser.start, DVec3::new(3.0, 1.0, 0.3));
        assert_eq!(riser.end, DVec3::new(3.0, 1.0, 2.7));
        assert_eq!(state.members.pipe.rise(), None);
        // and the run goes on up there
        click(&mut doc, level, DVec2::new(3.0, 4.0), &mut state, &mut sel).unwrap();
        let top = pipes(&doc).into_iter().find(|p| p.end.y == 4.0).unwrap();
        assert_eq!((top.start.z, top.end.z), (2.7, 2.7));
        // a drop and the next pipe in one click
        crate::memberstool::set_option(&mut state, "member.pipe_height", 1.0);
        click(&mut doc, level, DVec2::new(5.0, 4.0), &mut state, &mut sel).unwrap();
        let all = pipes(&doc);
        assert_eq!(all.len(), n + 5);
        assert!(all
            .iter()
            .any(|p| p.is_vertical() && p.start.z == 2.7 && p.end.z == 1.0));
        assert!(all.iter().any(|p| p.end == DVec3::new(5.0, 4.0, 1.0)));
    }

    #[test]
    fn a_run_joins_the_pipes_already_drawn() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        assert!(action(&mut state.members.pipe, "pipe", "SV"));
        state.members.pipe.height = 2.5;
        action(&mut state.members.pipe, "pipe.size", "32");
        click(&mut doc, level, DVec2::new(1.0, 1.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(5.0, 1.0), &mut state, &mut sel).unwrap();
        state.cancel();
        // near its end: the end itself, at its height
        let n = pipe_node_at(doc.model(), level, DVec2::new(5.05, 1.04), 0.0, None).unwrap();
        assert_eq!(n.at, DVec3::new(5.0, 1.0, 2.5));
        assert_eq!((n.system.as_str(), n.nominal_mm), ("SV", 32.0));
        // along it: the point of its axis
        let m = pipe_node_at(doc.model(), level, DVec2::new(3.0, 1.08), 0.0, None).unwrap();
        assert!((m.at - DVec3::new(3.0, 1.0, 2.5)).length() < 1e-9);
        assert!(pipe_node_at(doc.model(), level, DVec2::new(3.0, 1.5), 0.0, None).is_none());
        assert!(pipe_node_at(doc.model(), level, DVec2::new(3.0, 1.0), 0.0, Some("TV")).is_none());

        // another system in the bar: started or ended on the water pipe,
        // a sewer run stays sewer, its own size and height, joins nothing
        // and cuts nothing (George 2026-12-04)
        assert!(action(&mut state.members.pipe, "pipe", "K"));
        let k = state.members.pipe.clone();
        let count = doc.model().len();
        click(
            &mut doc,
            level,
            DVec2::new(5.03, 1.02),
            &mut state,
            &mut sel,
        )
        .unwrap();
        let d = &state.members.pipe;
        assert_eq!(
            (d.system.as_str(), d.nominal_mm, d.z_now()),
            ("K", k.nominal_mm, k.height)
        );
        assert_eq!(state.pending, Some(DVec2::new(5.03, 1.02)));
        click(&mut doc, level, DVec2::new(5.0, 3.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(3.0, 1.03), &mut state, &mut sel).unwrap();
        assert!(
            state.pending.is_some(),
            "not joined to the water: the run goes on"
        );
        state.cancel();
        assert_eq!(
            doc.model().len(),
            count + 2,
            "two sewer pipes, the water pipe not split"
        );
        let water: Vec<(f64, f64)> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.system == "SV" => Some((p.start.x, p.end.x)),
                _ => None,
            })
            .collect();
        assert_eq!(water, vec![(1.0, 5.0)]);

        // a low run ended on the high pipe rises to it there, and ends
        assert!(action(&mut state.members.pipe, "pipe", "SV"));
        state.members.pipe.height = 0.3;
        click(&mut doc, level, DVec2::new(2.0, 4.0), &mut state, &mut sel).unwrap();
        let before = doc.model().len();
        click(
            &mut doc,
            level,
            DVec2::new(2.03, 1.05),
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert_eq!(
            doc.model().len(),
            before + 3,
            "the pipe, its rise and the high pipe split where it joins"
        );
        assert!(state.pending.is_none());
        let rise = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.is_vertical() => Some(p.clone()),
                _ => None,
            })
            .next()
            .unwrap();
        assert!(
            (rise.start - DVec3::new(2.03, 1.0, 0.3)).length() < 1e-9,
            "{rise:?}"
        );
        assert!((rise.end - DVec3::new(2.03, 1.0, 2.5)).length() < 1e-9);
    }

    #[test]
    fn a_drain_branch_arriving_under_the_pipe_it_joins_slopes_to_it_never_climbs() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        // a foul collector at -0,6 falling 2 % along x
        assert!(action(&mut state.members.pipe, "pipe", "K"));
        state.members.pipe.height = -0.6;
        click(&mut doc, level, DVec2::new(1.0, 1.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(6.0, 1.0), &mut state, &mut sel).unwrap();
        state.cancel();
        let main_z = |doc: &Document| {
            doc.model()
                .iter()
                .find_map(|e| match &e.kind {
                    ElementKind::Pipe(p) if p.start.truncate() == DVec2::new(1.0, 1.0) => {
                        Some(p.end.z)
                    }
                    _ => None,
                })
                .unwrap()
        };
        // a branch from -0,6 three metres off arrives 6 cm lower, under it
        state.members.pipe.height = -0.6;
        click(&mut doc, level, DVec2::new(3.0, 4.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(3.0, 1.03), &mut state, &mut sel).unwrap();
        assert!(state.pending.is_none(), "joined");
        let k: Vec<Pipe> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.system == "K" => Some(p.clone()),
                _ => None,
            })
            .collect();
        assert!(!k.iter().any(|p| p.is_vertical()), "no piece up: {k:?}");
        let branch = k
            .iter()
            .find(|p| p.start.truncate() == DVec2::new(3.0, 4.0))
            .unwrap();
        // the main split at x 3: its first part ends where the branch does
        assert!((branch.end.z - main_z(&doc)).abs() < 1e-9, "{branch:?}");
        assert!(branch.end.z < branch.start.z, "it still falls");
    }

    #[test]
    fn the_circulation_ends_on_the_hot_water_with_a_tee() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        // the hot water along at -0,09
        assert!(action(&mut state.members.pipe, "pipe", "TV"));
        state.members.pipe.height = -0.09;
        click(&mut doc, level, DVec2::new(1.0, 1.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(5.0, 1.0), &mut state, &mut sel).unwrap();
        state.cancel();
        // the circulation at 0,2 ended on its middle
        assert!(action(&mut state.members.pipe, "pipe", "C"));
        state.members.pipe.height = 0.2;
        click(&mut doc, level, DVec2::new(3.0, 3.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(3.0, 1.03), &mut state, &mut sel).unwrap();
        assert!(state.pending.is_none(), "joined: the run ends");
        let of = |code: &str| -> Vec<Pipe> {
            doc.model()
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Pipe(p) if p.system == code => Some(p.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(of("TV").len(), 2, "the hot water split at the tee");
        let c = of("C");
        let along = c.iter().find(|p| !p.is_vertical()).unwrap();
        assert!((along.end - DVec3::new(3.0, 1.0, 0.2)).length() < 1e-9);
        // down to the hot water's axis
        assert!(c
            .iter()
            .any(|p| p.is_vertical() && (p.start.z.min(p.end.z) + 0.09).abs() < 1e-9));
        // the cold water still does not end on the hot water
        assert!(action(&mut state.members.pipe, "pipe", "SV"));
        state.members.pipe.height = -0.09;
        click(&mut doc, level, DVec2::new(4.0, 3.0), &mut state, &mut sel).unwrap();
        click(&mut doc, level, DVec2::new(4.0, 1.0), &mut state, &mut sel).unwrap();
        assert!(state.pending.is_some(), "not joined to another medium");
    }

    #[test]
    fn a_circulation_run_from_its_old_end_joins_the_hot_water_beside_it() {
        // George's drawing: the hot water drops by a riser at (2,09; 0,265)
        // and runs on at -0,09; his circulation stops 10 cm from the riser
        use creabim_core::{Document, Element, Transaction};
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let mut tx = Transaction::new("drawn");
        for (sys, a, b) in [
            ("TV", [2.09, 0.33, 0.5], [2.09, 0.265, 0.5]),
            ("TV", [2.09, 0.265, 0.5], [2.09, 0.265, -0.09]),
            ("TV", [2.09, 0.265, -0.09], [2.09, 0.41, -0.09]),
            ("TV", [2.09, 0.41, -0.09], [4.198, 0.41, -0.09]),
            ("C", [4.26, 0.367, -0.08], [2.09, 0.367, -0.08]),
        ] {
            let mut d = PipeDraft {
                system: sys.into(),
                ..PipeDraft::default()
            };
            d.system = sys.into();
            let mut p = d.pipe(level, DVec2::new(a[0], a[1]), DVec2::new(b[0], b[1]));
            p.start = DVec3::from(a);
            p.end = DVec3::from(b);
            tx = tx.insert(Element::new("p", ElementKind::Pipe(p)));
        }
        doc.commit(tx).unwrap();
        assert!(action(&mut state.members.pipe, "pipe", "C"));
        state.members.pipe.height = -0.08;
        // on from the circulation's end to the riser 10 cm away
        click(
            &mut doc,
            level,
            DVec2::new(2.09, 0.367),
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert!(state.pending.is_some(), "started");
        click(
            &mut doc,
            level,
            DVec2::new(2.09, 0.27),
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert!(
            state.pending.is_none(),
            "joined to the hot water: the run ends"
        );
        // its last piece ends on the hot water
        let pipes: Vec<Pipe> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        let on_tv = |at: DVec3| {
            pipes.iter().filter(|p| p.system == "TV").any(|p| {
                let run = p.end - p.start;
                let t = ((at - p.start).dot(run) / run.length_squared()).clamp(0.0, 1.0);
                (p.start + run * t).distance(at) < 1e-6
            })
        };
        assert!(
            pipes
                .iter()
                .filter(|p| p.system == "C")
                .any(|p| on_tv(p.start) || on_tv(p.end)),
            "{pipes:?}"
        );
        // at the riser's bend, where the elbow becomes a tee
        let bend = DVec3::new(2.09, 0.265, -0.09);
        assert!(
            pipes
                .iter()
                .filter(|p| p.system == "C")
                .any(|p| p.start.distance(bend) < 1e-6 || p.end.distance(bend) < 1e-6),
            "{pipes:?}"
        );
    }

    #[test]
    fn a_riser_takes_a_tee_at_the_runs_height_or_the_end_picked() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        assert!(action(&mut state.members.pipe, "pipe", "SV"));
        // a riser from the floor's inside (-0,25) up to 1,9
        state.members.pipe.height = -0.25;
        click(&mut doc, level, DVec2::new(3.0, 2.0), &mut state, &mut sel).unwrap();
        crate::memberstool::set_option(&mut state, "member.pipe_height", 1.9);
        click(&mut doc, level, DVec2::new(3.0, 2.0), &mut state, &mut sel).unwrap();
        state.cancel();
        let risers = |doc: &Document| {
            doc.model()
                .iter()
                .filter(|e| matches!(&e.kind, ElementKind::Pipe(p) if p.is_vertical()))
                .count()
        };
        assert_eq!(risers(&doc), 1);

        // a run at 1,2 ended on it: a tee there, the riser split in two
        state.members.pipe.height = 1.2;
        click(&mut doc, level, DVec2::new(1.0, 2.0), &mut state, &mut sel).unwrap();
        click(
            &mut doc,
            level,
            DVec2::new(3.02, 2.03),
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert!(state.pending.is_none(), "joined: the run ends");
        assert_eq!(risers(&doc), 2, "split at the tee, no riser added");
        let hz = doc.model().iter().find_map(|e| match &e.kind {
            ElementKind::Pipe(p) if !p.is_vertical() && p.start.x == 1.0 => Some(p.clone()),
            _ => None,
        });
        assert!((hz.unwrap().end - DVec3::new(3.0, 2.0, 1.2)).length() < 1e-9);

        // started on it with "bottom end": on from -0,25 into the floor
        action(&mut state.members.pipe, "pipe.riser", "bottom");
        state.members.pipe.height = 1.2;
        let text = hover_text(
            doc.model(),
            level,
            DVec2::new(3.0, 2.0),
            &state.members.pipe,
            false,
        );
        let text = text.unwrap();
        assert!(
            text.ends_with("-0,250") || text.ends_with("-0.250"),
            "{text}"
        );
        click(&mut doc, level, DVec2::new(3.01, 2.0), &mut state, &mut sel).unwrap();
        assert_eq!(state.members.pipe.z_now(), -0.25);
        // and "top end": from 1,9
        state.cancel();
        action(&mut state.members.pipe, "pipe.riser", "top");
        click(&mut doc, level, DVec2::new(3.01, 2.0), &mut state, &mut sel).unwrap();
        assert_eq!(state.members.pipe.z_now(), 1.9);
    }

    /// George's sewer, drawn stack first and the fixtures joined to it one
    /// by one, sizes changed as he draws (George 2026-12-04).
    /// George 2026-12-11 ("blbuvzdorne"): a D50 drawn onto a Wavin AS+
    /// stack 2 cm under the WC's branch gets its own fitting where the
    /// two fit, by the maker's laying lengths, as picked in the bar.
    #[test]
    fn a_branch_drawn_too_near_another_on_a_stack_is_moved_where_the_fittings_fit() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let k = |state: &mut crate::planview::PlanState, dn: &str, h: f64| {
            assert!(action(&mut state.members.pipe, "pipe", "K"));
            action(&mut state.members.pipe, "pipe.type", "WAS");
            action(&mut state.members.pipe, "pipe.size", dn);
            state.members.pipe.height = h;
        };
        let stack = DVec2::new(4.0, 3.0);
        k(&mut state, "100", -0.6);
        click(&mut doc, level, stack, &mut state, &mut sel).unwrap();
        crate::memberstool::set_option(&mut state, "member.pipe_height", 2.3);
        click(&mut doc, level, stack, &mut state, &mut sel).unwrap();
        state.cancel();
        // the WC's branch, then the D50 arriving 2 cm under it
        k(&mut state, "100", 0.06);
        click(
            &mut doc,
            level,
            stack + DVec2::new(0.45, 0.0),
            &mut state,
            &mut sel,
        )
        .unwrap();
        click(&mut doc, level, stack, &mut state, &mut sel).unwrap();
        state.cancel();
        k(&mut state, "50", 0.04);
        assert_eq!(
            state.members.pipe.stack_join,
            crate::stackjoin::StackJoin::Own
        );
        click(
            &mut doc,
            level,
            stack + DVec2::new(0.0, 0.6),
            &mut state,
            &mut sel,
        )
        .unwrap();
        click(&mut doc, level, stack, &mut state, &mut sel).unwrap();
        state.cancel();
        let ends: Vec<(f64, f64)> = doc
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.start.truncate().distance(p.end.truncate()) > 0.1 => {
                    Some((p.outer_mm, p.end.z))
                }
                _ => None,
            })
            .collect();
        let wc = ends.iter().find(|e| e.0 > 100.0).unwrap().1;
        let d50 = ends.iter().find(|e| e.0 < 60.0).unwrap().1;
        assert!(wc - d50 >= 0.172 - 1e-6, "{wc} {d50}");
        assert!(creabim_services::fittings::short_pieces(doc.model()).is_empty());
    }

    #[test]
    fn a_sewer_is_drawn_stack_first_then_fixtures_joined_with_reducers() {
        use creabim_core::Document;
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let basin = creabim_core::catalogue::starter("starter/washbasin").unwrap();
        let (tx, _) =
            creabim_core::objects::place(doc.model(), &basin, level, DVec2::new(1.0, 3.0), 0.0);
        doc.commit(tx).unwrap();
        let out = connector_at(doc.model(), level, DVec2::new(1.0, 3.0), Some("K")).unwrap();
        let mut state = crate::planview::PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let drains = |doc: &Document| -> Vec<Pipe> {
            doc.model()
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Pipe(p) if p.system == "K" => Some(p.clone()),
                    _ => None,
                })
                .collect()
        };
        // the stack: DN 100 from the floor up through the storey
        assert!(action(&mut state.members.pipe, "pipe", "K"));
        state.members.pipe.height = -0.5;
        let stack = DVec2::new(4.0, 3.0);
        click(&mut doc, level, stack, &mut state, &mut sel).unwrap();
        crate::memberstool::set_option(&mut state, "member.pipe_height", 2.6);
        click(&mut doc, level, stack, &mut state, &mut sel).unwrap();
        state.cancel();
        assert_eq!(drains(&doc).len(), 1);

        // 1) from the basin's outlet to the stack: it falls 2 % and tees
        // into the stack where it reaches it, no sliver up or down there
        assert!(action(&mut state.members.pipe, "pipe", "K"));
        click(&mut doc, level, out.at.truncate(), &mut state, &mut sel).unwrap();
        assert_eq!(
            state.members.pipe.nominal_mm, out.dn,
            "as big as the outlet"
        );
        click(
            &mut doc,
            level,
            stack + DVec2::new(0.03, 0.02),
            &mut state,
            &mut sel,
        )
        .unwrap();
        assert!(state.pending.is_none(), "joined to the stack: the run ends");
        let all = drains(&doc);
        assert_eq!(all.len(), 3, "the branch and the stack cut in two: {all:?}");
        let branch = all.iter().find(|p| !p.is_vertical()).unwrap();
        let fall = out.at.truncate().distance(stack) * 0.02;
        assert!((branch.start.z - out.at.z).abs() < 1e-9);
        assert!((branch.end.z - (out.at.z - fall)).abs() < 1e-9);
        assert!(all
            .iter()
            .filter(|p| p.is_vertical())
            .all(|p| p.start.z.min(p.end.z) == -0.5
                || (p.start.z.min(p.end.z) - branch.end.z).abs() < 1e-9));
        let fittings = creabim_services::fittings::derive(doc.model());
        let tee = fittings
            .iter()
            .find(|f| f.system == "K" && f.kind == creabim_services::fittings::FittingKind::Branch)
            .unwrap();
        // SiTech+ makes no 87,5° 110/40 branch: its 45° one and a 45°
        // elbow on the branch, as it is put together (George 2026-12-09)
        assert_eq!(tee.angle, Some(45.0));
        assert!(tee.label.contains("110/40"), "{}", tee.label);
        assert!(fittings.iter().any(|f| f.system == "K"
            && f.kind == creabim_services::fittings::FittingKind::Elbow
            && f.angle == Some(45.0)
            && f.d == [40.0]));

        // 2) from the stack to a fixture: a tee in the stack in the size
        // picked in the bar, climbing by its slope to the outlet; the size
        // changed on the way: a reducer there, the run going on
        assert!(action(&mut state.members.pipe, "pipe", "K"));
        action(&mut state.members.pipe, "pipe.size", "70");
        state.members.pipe.height = -0.25;
        click(
            &mut doc,
            level,
            stack + DVec2::new(0.02, -0.03),
            &mut state,
            &mut sel,
        )
        .unwrap();
        let d = &state.members.pipe;
        assert!(
            d.upstream,
            "from a tee in the stack it goes up to a fixture"
        );
        assert_eq!((d.nominal_mm, d.z_now()), (70.0, -0.25));
        click(&mut doc, level, DVec2::new(4.0, 1.0), &mut state, &mut sel).unwrap();
        // the size changed in the bar: the run goes on from its point
        action(&mut state.members.pipe, "pipe.size", "50");
        assert!(state.pending.is_some() && state.members.pipe.last_z.is_some());
        click(&mut doc, level, DVec2::new(2.0, 1.0), &mut state, &mut sel).unwrap();
        let all = drains(&doc);
        let first = all
            .iter()
            .find(|p| p.end.truncate() == DVec2::new(4.0, 1.0))
            .unwrap();
        let second = all
            .iter()
            .find(|p| p.start.truncate() == DVec2::new(4.0, 1.0))
            .unwrap();
        assert_eq!((first.nominal_mm, second.nominal_mm), (70.0, 50.0));
        assert!((first.end.z - (-0.25 + 0.04)).abs() < 1e-9, "climbs 2 %");
        assert!((second.start - first.end).length() < 1e-12, "joined");
        assert!(second.end.z > second.start.z);
        let fittings = creabim_services::fittings::derive(doc.model());
        let at = |f: &creabim_services::fittings::Fitting| {
            (f.pos.truncate() - DVec2::new(4.0, 1.0)).length() < 1e-6
        };
        use creabim_services::fittings::FittingKind as K;
        assert!(fittings
            .iter()
            .any(|f| at(f) && f.kind == K::Reducer && f.label.contains("75/50")));
        assert!(fittings
            .iter()
            // the maker's square elbow: SiTech+ 87,5°
            .any(|f| at(f) && f.kind == K::Elbow && f.angle == Some(87.5)));
        // a run from the open end it left goes on climbing (that end is its
        // upper one), from the stack's foot it falls on to the sewer
        state.cancel();
        assert!(drain_goes_up(doc.model(), level, second.end, "K"));
        let foot = stack.extend(-0.5);
        assert!(!drain_goes_up(doc.model(), level, foot, "K"));
    }
}
