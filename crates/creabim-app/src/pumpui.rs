//! Circulating pumps from the calculation windows (George 2026-12-04):
//! the pump the calculation chose for its duty point, the makers' pumps
//! with the head each gives there, and the button that puts it on the
//! pipes (a hot water circulation's by the heater, a heating pump on the
//! supply by the heat source, a mixing group before an underfloor
//! heating manifold), with its label in the storey's plans.

use creabim_core::fixture::ConnKind;
use creabim_core::{ElementId, ElementKind, Model, Transaction};
use creabim_services::circpump::{self, CircPump};
use eframe::egui;

/// Which pump.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PumpRole {
    /// The hot water circulation's (C).
    Circulation,
    /// The heating's, on the supply (UKP) by the source.
    Heating,
    /// An underfloor heating manifold's mixing group, on the supply
    /// before it.
    Mixing(ElementId),
}

impl PumpRole {
    fn system(self) -> &'static str {
        match self {
            PumpRole::Circulation => "C",
            _ => "UKP",
        }
    }

    /// The plans its label goes in.
    fn trade(self) -> creabim_core::viewmodes::Trade {
        match self {
            PumpRole::Circulation => creabim_core::viewmodes::Trade::Plumbing,
            _ => creabim_core::viewmodes::Trade::Heating,
        }
    }

    /// Its element's name.
    fn name(self) -> &'static str {
        match self {
            PumpRole::Circulation => "Cirkulačné čerpadlo",
            PumpRole::Heating => "Obehové čerpadlo vykurovania",
            PumpRole::Mixing(_) => "Zmiešavacia čerpadlová skupina",
        }
    }

    /// A pump on the pipes of the model is this one.
    fn is(self, model: &Model, v: &creabim_core::mep::Valve) -> bool {
        if v.kind != "cerpadlo" {
            return false;
        }
        let Some(ElementKind::Pipe(p)) = model.get(v.pipe).map(|e| &e.kind) else {
            return false;
        };
        if p.system != self.system() {
            return false;
        }
        let mixing = v
            .product
            .as_deref()
            .and_then(circpump::by_id)
            .and_then(|x| x.group)
            .is_some_and(|g| g.mixing);
        match self {
            PumpRole::Circulation => true,
            PumpRole::Heating => !mixing,
            // the group of the manifold's storey
            PumpRole::Mixing(m) => {
                mixing
                    && matches!(model.get(m).map(|e| &e.kind),
                        Some(ElementKind::Object(o)) if o.level == p.level)
            }
        }
    }
}

/// The pump of `role` already on the pipes.
pub fn placed(model: &Model, role: PumpRole) -> Option<&creabim_core::Element> {
    model
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::Valve(v) if role.is(model, v)))
}

/// Puts the pump `product` for `q_m3h` against `h_m` on the pipes, with
/// its label in the storey's water or heating plans; one already there
/// takes the make and the duty point instead. The transaction and the
/// pump.
pub fn place_tx(
    model: &Model,
    role: PumpRole,
    product: Option<&CircPump>,
    q_m3h: f64,
    h_m: f64,
) -> Option<(Transaction, ElementId)> {
    let product = product.map(|p| p.id.to_string());
    if let Some(e) = placed(model, role) {
        let mut after = e.clone();
        let mut level = None;
        if let ElementKind::Valve(v) = &mut after.kind {
            if product.is_some() {
                v.product = product;
            }
            v.flow_m3h = Some(q_m3h);
            v.head_m = Some(h_m);
            level = v.host(model).map(|p| p.level);
        }
        let mut tx = Transaction::new("Pump").replace(e.clone(), after);
        for tag in level
            .map(|l| creabim_geom::mep::pump_tags(model, e.id, l, role.trade()))
            .unwrap_or_default()
        {
            tx = tx.insert(tag);
        }
        return Some((tx, e.id));
    }
    let (pipe, at, back) = match role {
        PumpRole::Circulation => circpump::place(model)?,
        PumpRole::Heating => circpump::place_on(model, "UKP", ConnKind::UKP, None, false)?,
        PumpRole::Mixing(m) => circpump::place_on(model, "UKP", ConnKind::UKP, Some(m), false)?,
    };
    let mut v = creabim_core::mep::Valve::new(pipe, at, "cerpadlo");
    v.product = product;
    v.flow_m3h = Some(q_m3h);
    v.head_m = Some(h_m);
    v.flow_back = back;
    let level = match model.get(pipe).map(|e| &e.kind) {
        Some(ElementKind::Pipe(p)) => p.level,
        _ => return None,
    };
    let e = creabim_core::Element::new(role.name(), ElementKind::Valve(v));
    let id = e.id;
    let mut tx = Transaction::new("Pump").insert(e);
    for tag in creabim_geom::mep::pump_tags(model, id, level, role.trade()) {
        tx = tx.insert(tag);
    }
    Some((tx, id))
}

/// A pump's power input, W: "7", "4–40", "–" when not printed.
pub fn p1_text(p: &CircPump) -> String {
    let num = crate::i18n::num;
    match p.p1_w {
        Some((a, b)) if a == b => num(b, 0),
        Some((a, b)) => format!("{}–{}", num(a, 0), num(b, 0)),
        None => "–".into(),
    }
}

/// The chosen pump, the button that puts it in (`place` set to `role`
/// when pressed) and the makers' pumps `list` with the head each gives
/// at `q_m3h` against `h_m`.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    ui: &mut egui::Ui,
    model: &Model,
    role: PumpRole,
    chosen: Option<&CircPump>,
    list: Vec<&'static CircPump>,
    q_m3h: f64,
    h_m: f64,
    select: &mut Option<ElementId>,
    place: &mut Option<PumpRole>,
) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let there = placed(model, role);
    ui.horizontal_wrapped(|ui| match chosen {
        Some(p) => {
            ui.label(format!("{}:", t("Proposed pump")));
            ui.strong(format!("{} ({})", p.full_name(), p.article));
        }
        None => {
            ui.colored_label(
                ui.visuals().error_fg_color,
                t("No pump in the catalogue carries this duty point: lower the losses (larger pipes) or split the circuits."),
            );
        }
    });
    ui.horizontal(|ui| {
        let label = if there.is_some() {
            t("Update the pump in the model")
        } else {
            t("Place the pump")
        };
        let hint = match role {
            PumpRole::Circulation => t("On the circulation (C) where it comes back to the heater, its symbol OČ and its label in the water plans"),
            PumpRole::Heating => t("On the heating supply (UKP) by the heat source, its symbol OČ and its label in the heating plans"),
            PumpRole::Mixing(_) => t("On the heating supply (UKP) before the manifold, its symbol OČ and its label in the heating plans"),
        };
        if ui
            .add_enabled(q_m3h > 0.0, egui::Button::new(label))
            .on_hover_text(hint)
            .clicked()
        {
            *place = Some(role);
        }
        if let Some(e) = there {
            if ui.link(t("Show the pump")).clicked() {
                *select = Some(e.id);
            }
        }
    });
    let id = match role {
        PumpRole::Circulation => "pumps.c".to_string(),
        PumpRole::Heating => "pumps.ukp".to_string(),
        PumpRole::Mixing(m) => format!("pumps.mix.{m:?}"),
    };
    egui::CollapsingHeader::new(t("Pumps of the catalogue"))
        .id_salt(&id)
        .show(ui, |ui| {
            egui::Grid::new(format!("{id}.grid"))
                .striped(true)
                .num_columns(6)
                .show(ui, |ui| {
                    for h in ["Pump", "Order no.", "Connection", "P1 W", "H at Q m", "Fits"] {
                        ui.strong(t(h));
                    }
                    ui.end_row();
                    for p in list {
                        let name = egui::RichText::new(p.full_name());
                        let name = if chosen.is_some_and(|c| c.id == p.id) {
                            name.strong()
                        } else {
                            name
                        };
                        ui.label(name).on_hover_text(p.about);
                        ui.label(p.article);
                        ui.label(format!("{}, {} mm", p.connection, num(p.port_mm, 0)));
                        ui.label(p1_text(p));
                        ui.label(p.head_at(q_m3h).map_or("–".to_string(), |h| num(h, 2)));
                        if p.fits(q_m3h, h_m) {
                            ui.label("✔");
                        } else {
                            ui.colored_label(ui.visuals().error_fg_color, "✘");
                        }
                        ui.end_row();
                    }
                });
            ui.weak(t("The head at Q on the straight line from the pump's highest head to its largest flow, as the makers print them; the curve itself runs above it. A pump group's own valves take (Q / kvs)² · 100 kPa."));
        });
}
