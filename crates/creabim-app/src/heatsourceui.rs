//! Heat sources from PilonDesigner's library
//! ([`creabim_core::catalogue::heat`]): a hot water cylinder, a gas
//! condensing boiler or a heat pump's units, picked from their range by
//! the heat load (a heat pump by its bivalence point,
//! [`creabim_services::hpsizing`]), then placed as any catalogue object.

use super::CreaBimApp;
use creabim_core::catalogue::heat::{self, HeatKind};
use creabim_core::results::{CalcValue, ResultSet, Unit};
use creabim_core::{ElementId, ElementKind, Model};
use creabim_services::hpsizing::{self, HpInput, Mass};
use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};

/// What the window is set to.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HeatSource {
    pub kind: HeatKind,
    pub size: u32,
    pub input: HpInput,
}

impl Default for HeatSource {
    fn default() -> Self {
        Self {
            kind: HeatKind::HpOutdoor,
            size: 9,
            input: HpInput::default(),
        }
    }
}

/// The calculation the window's settings are kept under in the project
/// (George 2026-12-06: opened again, the window shows what the project
/// has, not the defaults).
pub(super) const CALC: &str = "heatsource";

/// What the project keeps of the window: the kind by its id, so a kind
/// renamed or gone does not spoil the rest.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Kept {
    kind: String,
    size: u32,
    input: HpInput,
}

impl Kept {
    fn of(c: &HeatSource) -> Self {
        Self {
            kind: c.kind.id().to_string(),
            size: c.size,
            input: c.input,
        }
    }
}

/// The heat source placed in the model: its object, kind and size. The
/// indoor unit (or the boiler) names the kind, its outdoor unit the size;
/// an outdoor unit alone, then a cylinder alone, stand in for it.
pub(super) fn placed_source(model: &Model) -> Option<(ElementId, HeatKind, u32)> {
    let placed: Vec<(ElementId, HeatKind, u32)> = model
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Object(_)))
        .filter_map(|e| {
            let key = creabim_core::objects::type_of(model, e)?
                .catalogue
                .clone()?;
            let (k, size) = heat::of_key(&key)?;
            Some((e.id, k, size))
        })
        .collect();
    let first = |f: &dyn Fn(HeatKind) -> bool| placed.iter().copied().find(|p| f(p.1));
    let outdoor = first(&heat::is_hp_outdoor);
    let main = first(&|k| {
        (k.is_heat_pump() && !heat::is_hp_outdoor(k))
            || matches!(k, HeatKind::Boiler | HeatKind::BoilerCombi)
    });
    match (main, outdoor) {
        (Some((id, k, _)), Some((_, o, size)))
            if k.is_heat_pump() && k.is_midea() == o.is_midea() =>
        {
            Some((id, k, k.size(size)))
        }
        (Some(m), _) => Some(m),
        (None, Some(o)) => Some(o),
        (None, None) => first(&|k| k == HeatKind::Cylinder),
    }
}

/// [`CreaBimApp::designed_heat_pump`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DesignedPump {
    pub size: u32,
    pub t_flow: f64,
    pub heating: Option<f64>,
    pub water: Option<f64>,
}

/// What the window found, to keep in the project: its settings, and the
/// sizing's results on the placed heat source and for the building.
fn found(model: &Model, c: &HeatSource) -> ResultSet {
    type V = CalcValue;
    let mut s = ResultSet::new(CALC, "Zdroj tepla", "STN EN 15450").with_settings(&Kept::of(c));
    let i = &c.input;
    let mut v = vec![
        V::text("source", "Zdroj tepla", heat::describe(c.kind, c.size).name),
        V::num(
            "heat_load",
            "Výpočtový tepelný príkon ΦHL",
            i.heat_load,
            Unit::KW,
        ),
    ];
    if c.kind.is_heat_pump() {
        let r = hpsizing::size(i, &heat::curve_of(curve_kind(c.kind), c.size, i.t_flow));
        v.extend([
            V::num("size", "Rozmer", c.size as f64, Unit::KW),
            V::num("te", "Vonkajšia výpočtová teplota θe", i.te, Unit::C),
            V::num(
                "t_flow",
                "Teplota prívodu vykurovacej vody",
                i.t_flow,
                Unit::C,
            ),
            V::num("q_te", "Výkon pri θe", r.q_te, Unit::KW),
            V::num("need_te", "Potreba pri θe", r.need_te, Unit::KW),
        ]);
        if let Some(tb) = r.t_biv {
            v.push(V::num("t_biv", "Bod bivalencie", tb, Unit::C));
        }
        v.extend([
            V::num("backup", "Elektrický dohrev", r.backup, Unit::KW),
            V::text(
                "cylinder",
                "Zásobník TV",
                format!("{} l", crate::i18n::num(hpsizing::cylinder(i), 0)),
            ),
            V::num(
                "phi_dhw",
                "Výkon na ohrev TV Φ_DHW",
                hpsizing::dhw_kw(i),
                Unit::KW,
            ),
            V::num("f_hl", "f_HL", i.f_hl, Unit::None),
        ]);
    } else if c.kind == HeatKind::Cylinder {
        v.push(V::text("cylinder", "Zásobník TV", format!("{} l", c.size)));
    } else {
        v.push(V::num("size", "Menovitý výkon", c.size as f64, Unit::KW));
    }
    if let Some((id, _, _)) = placed_source(model) {
        s.put(id, v.clone());
    }
    s.put_system("", v);
    s
}

/// The project's parameter tables with the app's (STN EN 15450 tables 4
/// and 5 among them, when loaded).
fn tables_of(model: &creabim_core::Model) -> Vec<creabim_core::fireparams::ParamTable> {
    use creabim_core::fireparams::find;
    let own = model
        .project_info()
        .map(|(_, p)| p.fire_params.as_slice())
        .unwrap_or(&[]);
    [
        hpsizing::HP_DESIGN_FACTORS,
        hpsizing::DHW_CYLINDER_LOSS,
        hpsizing::DHW_PROFILES,
    ]
    .iter()
    .filter_map(|id| find(own, id).cloned())
    .collect()
}

fn mass_name(m: Option<Mass>) -> String {
    let t = crate::i18n::tr;
    match m {
        None => t("not chosen"),
        Some(Mass::Light) => {
            t("light (suspended ceilings, raised floors, light walls; C_th ≤ 20 Wh/m³K)")
        }
        Some(Mass::Medium) => {
            t("medium (concrete floors and ceilings, light walls; 20 < C_th < 40 Wh/m³K)")
        }
        Some(Mass::Heavy) => {
            t("heavy (concrete floors and ceilings, brick or concrete walls; C_th ≥ 40 Wh/m³K)")
        }
    }
}

/// The indoor unit's own tank as the cylinder, else the one set.
fn settle_tank(c: &mut HeatSource) {
    if let Some(l) = heat::tank_litres(c.kind) {
        c.input.cyl_l = Some(l);
    }
}

fn is_heat_pump(k: HeatKind) -> bool {
    k.is_heat_pump()
}

/// The outdoor unit whose curve sizes heat pump `k`: Midea's own, the
/// Panasonic kits for the rest (the indoor units belong to them).
pub(super) fn curve_kind(k: HeatKind) -> HeatKind {
    if k.is_midea() {
        HeatKind::HpOutdoorMidea
    } else {
        HeatKind::HpOutdoor
    }
}

/// The bivalence diagram: the building's need, the range's curves, the
/// one taken, θe and the bivalence point.
fn diagram(ui: &mut egui::Ui, i: &HpInput, kind: HeatKind, sel: u32) {
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 200.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let ink = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    let plot = egui::Rect::from_min_max(
        rect.min + Vec2::new(34.0, 8.0),
        rect.max - Vec2::new(10.0, 22.0),
    );
    let t0 = (-20.0_f64).min((i.te / 5.0).floor() * 5.0 - 5.0);
    let t1 = hpsizing::T_HEAT_LIMIT + 5.0;
    // the kits whose catalogue curve is known (A-7 to A7)
    let sizes: Vec<u32> = kind
        .sizes()
        .iter()
        .copied()
        .filter(|s| heat::has_curve_of(kind, *s))
        .collect();
    let top = sizes
        .iter()
        .map(|s| {
            let pts = heat::curve_of(kind, *s, i.t_flow);
            pts.iter().map(|x| x.1).fold(0.0, f64::max)
        })
        .fold(hpsizing::need(i, t0), f64::max);
    let qmax = (top / 2.0).ceil() * 2.0 + 2.0;
    let at = |t: f64, q: f64| {
        Pos2::new(
            plot.left() + ((t - t0) / (t1 - t0)) as f32 * plot.width(),
            plot.bottom() - (q / qmax) as f32 * plot.height(),
        )
    };
    let font = egui::FontId::proportional(10.0);
    let mut t = t0;
    while t <= t1 + 1e-9 {
        p.line_segment(
            [at(t, 0.0), at(t, qmax)],
            Stroke::new(0.5, weak.gamma_multiply(0.35)),
        );
        p.text(
            at(t, 0.0) + Vec2::new(0.0, 3.0),
            egui::Align2::CENTER_TOP,
            format!("{t:.0}"),
            font.clone(),
            weak,
        );
        t += 5.0;
    }
    let step = if qmax > 24.0 { 4.0 } else { 2.0 };
    let mut q = 0.0;
    while q <= qmax + 1e-9 {
        p.line_segment(
            [at(t0, q), at(t1, q)],
            Stroke::new(0.5, weak.gamma_multiply(0.35)),
        );
        p.text(
            at(t0, q) - Vec2::new(4.0, 0.0),
            egui::Align2::RIGHT_CENTER,
            format!("{q:.0}"),
            font.clone(),
            weak,
        );
        q += step;
    }
    let line = |f: &dyn Fn(f64) -> f64, stroke: Stroke| {
        let n = ((t1 - t0) * 2.0) as usize;
        let pts: Vec<Pos2> = (0..=n)
            .map(|k| {
                let t = t0 + k as f64 * 0.5;
                at(t, f(t))
            })
            .collect();
        p.add(egui::Shape::line(pts, stroke));
    };
    let blue = Color32::from_rgb(37, 99, 235);
    for s in &sizes {
        let pts = heat::curve_of(kind, *s, i.t_flow);
        if *s != sel {
            line(&|t| hpsizing::capacity(&pts, t), Stroke::new(1.0, weak));
        }
        p.text(
            at(t1, hpsizing::capacity(&pts, t1)) - Vec2::new(2.0, 1.0),
            egui::Align2::RIGHT_BOTTOM,
            s.to_string(),
            font.clone(),
            if *s == sel { blue } else { weak },
        );
    }
    line(
        &|t| hpsizing::need(i, t),
        Stroke::new(2.0, Color32::from_rgb(220, 38, 38)),
    );
    let pts = heat::curve_of(kind, sel, i.t_flow);
    line(&|t| hpsizing::capacity(&pts, t), Stroke::new(2.4, blue));
    p.line_segment([at(i.te, 0.0), at(i.te, qmax)], Stroke::new(1.0, blue));
    p.text(
        at(i.te, qmax) + Vec2::new(4.0, 0.0),
        egui::Align2::LEFT_TOP,
        format!("θe = {:.0} °C", i.te),
        font.clone(),
        blue,
    );
    if let Some(tb) = hpsizing::size(i, &pts).t_biv {
        p.circle(
            at(tb, hpsizing::need(i, tb)),
            4.5,
            Color32::from_rgb(245, 158, 11),
            Stroke::new(1.0, ink),
        );
    }
    p.text(
        Pos2::new(plot.center().x, rect.bottom()),
        egui::Align2::CENTER_BOTTOM,
        "θ [°C] · [kW]",
        font,
        weak,
    );
}

impl CreaBimApp {
    /// `heat:scheme` from the heat source's icon: the plant room's
    /// connection scheme on its sheet, made when missing, and opened.
    pub(super) fn heat_scheme_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "heat" || arg != "scheme" {
            return false;
        }
        match creabim_geom::docset::heating_scheme_sheet(self.doc.model()) {
            None => {
                self.status = "Place a heat source or a hot water cylinder first: the scheme is generated from them.".into();
            }
            Some((tx, sheet)) => {
                if let Some(tx) = tx {
                    let r = self.doc.commit(tx);
                    self.report(
                        r,
                        "Plant room connection scheme: its sheet made under Drawings to print. It redraws itself as the model changes.",
                    );
                }
                self.active_view = Some(sheet);
            }
        }
        true
    }

    /// `heat:source` from the Heating tab: open the window.
    pub(super) fn heat_source_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "heat" || arg != "source" {
            return false;
        }
        if self.heat_source.is_none() {
            let c = self.heat_source_loaded();
            self.heat_source_opened = Some(c.clone());
            self.heat_source = Some(c);
        }
        true
    }

    /// The window as the project has it (George 2026-12-06): the heat
    /// source placed in the model (its kind and size), the settings the
    /// window last kept in the project, and the heat load and θe of the
    /// model's heat loss now. With nothing kept, the defaults, the
    /// cylinder's loss by STN EN 15450 tab. 5 and, with nothing placed,
    /// the size the bivalence point asks.
    /// The heating water's flow temperature the heat source window works
    /// with (open, else as written), °C; none: never set.
    pub(super) fn heat_flow_temp(&self) -> Option<f64> {
        match &self.heat_source {
            Some(c) => Some(c.input.t_flow),
            None => self.saved_settings::<Kept>(CALC).map(|k| k.input.t_flow),
        }
    }

    /// The heat pump of the design: placed in the model, or kept from this
    /// window; its size, kW, the flow temperature, and the maker's seasonal
    /// factors for heating and for hot water. None without a heat pump.
    pub(super) fn designed_heat_pump(&self) -> Option<DesignedPump> {
        let model = self.doc.model();
        let kept: Option<Kept> = self.saved_settings(CALC);
        if placed_source(model).is_none() && kept.is_none() && self.heat_source.is_none() {
            return None;
        }
        let c = match &self.heat_source {
            Some(c) => c.clone(),
            None => self.heat_source_loaded(),
        };
        if !c.kind.is_heat_pump() {
            return None;
        }
        // never set in this window: 35 °C goes with underfloor heating only
        let t_flow = self.heat_flow_temp().unwrap_or_else(|| {
            let ufh = model
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()));
            if ufh {
                35.0
            } else {
                55.0
            }
        });
        Some(DesignedPump {
            size: c.size,
            t_flow,
            heating: heat::seasonal(c.kind, c.size, t_flow),
            water: heat::seasonal_dhw(c.kind, c.size),
        })
    }

    pub(super) fn heat_source_loaded(&self) -> HeatSource {
        let model = self.doc.model();
        let mut c = HeatSource::default();
        let kept: Option<Kept> = self.saved_settings(CALC);
        if let Some(k) = &kept {
            if let Some(kind) = HeatKind::ALL.into_iter().find(|x| x.id() == k.kind) {
                c.kind = kind;
                c.size = kind.size(k.size);
            }
            c.input = k.input;
        }
        let placed = placed_source(model);
        if let Some((_, k, size)) = placed {
            c.kind = k;
            c.size = k.size(size);
        }
        let from_model = self.hp_input_from_model();
        if let Some(i) = from_model {
            c.input.heat_load = i.heat_load;
            c.input.te = i.te;
        }
        settle_tank(&mut c);
        if kept.is_none() {
            let tables = tables_of(model);
            // the loss adds to the volume needed, which picks the loss:
            // a few rounds settle it
            for _ in 0..4 {
                if let Some(l) = hpsizing::cylinder_loss_of(&tables, hpsizing::cylinder(&c.input)) {
                    c.input.loss_kwh = l;
                }
            }
            if placed.is_none() && from_model.is_some() && c.kind.is_heat_pump() {
                c.size = hpsizing::recommend_of(curve_kind(c.kind), &c.input);
            }
        }
        c
    }

    /// The heat pump's input from the model's heat loss (STN EN 12831-1,
    /// with the project's locality): none without rooms.
    pub(super) fn hp_input_from_model(&self) -> Option<HpInput> {
        let o = self.heat_opts();
        let b = creabim_services::heatloss::building(self.doc.model(), &o);
        if b.rooms.is_empty() || b.phi <= 0.0 {
            return None;
        }
        let mut i = self
            .heat_source
            .as_ref()
            .map_or_else(HpInput::default, |c| c.input);
        i.heat_load = (b.phi / 1000.0).clamp(0.5, 200.0);
        i.te = o.te.clamp(-25.0, 0.0);
        Some(i)
    }

    /// A heat pump unit from the catalogue, sized by the model's heat
    /// loss (its bivalence point) when it has rooms: the catalogue's own
    /// size only stands in until then.
    pub(super) fn sized_heat_unit(
        &self,
        c: creabim_core::objects::CatalogueObject,
    ) -> creabim_core::objects::CatalogueObject {
        let kind = [
            HeatKind::HpOutdoor,
            HeatKind::HpOutdoorMidea,
            HeatKind::HpIndoor,
            HeatKind::HpIndoorCylinder,
        ]
        .into_iter()
        .find(|k| {
            c.key
                .strip_prefix(&format!("heat-{}-", k.id().to_lowercase()))
                .is_some_and(|n| n.parse::<u32>().is_ok())
        });
        match (kind, self.hp_input_from_model()) {
            (Some(k), Some(i)) => heat::unit(k, hpsizing::recommend_of(curve_kind(k), &i)),
            _ => c,
        }
    }

    /// The Midea outdoor unit's size the catalogue's Midea block places,
    /// and whether it is the heat loss's own: the one picked in the block,
    /// else the heat source window's Midea size, else the size the model's
    /// heat loss recommends, else 8 kW.
    pub(super) fn midea_size(&self) -> (u32, bool) {
        if let Some(s) = self.midea_out {
            return (HeatKind::HpOutdoorMidea.size(s), false);
        }
        if let Some(c) = self.heat_source.as_ref().filter(|c| c.kind.is_midea()) {
            return (HeatKind::HpOutdoorMidea.size(c.size), true);
        }
        match self.hp_input_from_model() {
            Some(i) => (hpsizing::recommend_of(HeatKind::HpOutdoorMidea, &i), true),
            None => (8, false),
        }
    }

    /// The Midea indoor unit's kind the block places: the one picked in
    /// the block, else the heat source window's Midea indoor unit, else
    /// the hydronic box. The 190 l tank goes with 4–10 kW only: over that,
    /// the 240 l one.
    pub(super) fn midea_indoor(&self, size: u32) -> HeatKind {
        let k = self
            .midea_in
            .or_else(|| {
                self.heat_source
                    .as_ref()
                    .map(|c| c.kind)
                    .filter(|k| k.is_midea() && *k != HeatKind::HpOutdoorMidea)
            })
            .unwrap_or(HeatKind::HpIndoorMidea);
        if k == HeatKind::HpIndoorMideaTank190 && size > 10 {
            HeatKind::HpIndoorMideaTank240
        } else {
            k
        }
    }

    /// The window, while it is open.
    pub(super) fn heat_source_window(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.heat_source.clone() else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let mut open = true;
        let mut place = false;
        let mut write_now = false;
        // what the project would keep, worked out again only when the
        // model or the window changed
        let memo = self
            .memo
            .get("heat_source", self.doc.model(), c.clone(), || {
                let set = found(self.doc.model(), &c);
                let written = creabim_core::results::is_written(self.doc.model(), &set);
                (set, written)
            });
        let (set, written) = (memo.0.clone(), memo.1);
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Heat source"))
            .id(egui::Id::new("heat.source"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(240.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(480.0, 600.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                if super::calcresultsui::write_button(ui, written) {
                    write_now = true;
                }
                egui::ComboBox::from_id_salt("heat.source.kind")
                    .width(ui.available_width() - 8.0)
                    .selected_text(c.kind.name())
                    .show_ui(ui, |ui| {
                        for k in HeatKind::ALL {
                            if ui.selectable_label(c.kind == k, k.name()).clicked() && c.kind != k {
                                let was_hp = is_heat_pump(c.kind);
                                // the new indoor unit's own tank is the
                                // cylinder; leaving one, the volume needed
                                if heat::tank_litres(c.kind).is_some() {
                                    c.input.cyl_l = None;
                                }
                                c.kind = k;
                                settle_tank(&mut c);
                                c.size = match k {
                                    HeatKind::Cylinder => 200,
                                    HeatKind::Boiler => 20,
                                    HeatKind::BoilerCombi => 25,
                                    _ if was_hp => c.size,
                                    _ => 8,
                                };
                            }
                        }
                    });
                c.size = c.kind.size(c.size);
                let hp = is_heat_pump(c.kind);
                let boiler = matches!(c.kind, HeatKind::Boiler | HeatKind::BoilerCombi);
                let mut pick = None;
                egui::Grid::new("heat.source.grid")
                    .num_columns(2)
                    .spacing([14.0, 5.0])
                    .show(ui, |ui| {
                        let i = &mut c.input;
                        if hp || boiler {
                            ui.label(t("Design heat load"));
                            ui.add(
                                egui::DragValue::new(&mut i.heat_load)
                                    .range(0.5..=200.0)
                                    .speed(0.1)
                                    .suffix(" kW"),
                            );
                            ui.end_row();
                        }
                        if hp {
                            ui.label(t("Design outside temperature"));
                            ui.add(
                                egui::DragValue::new(&mut i.te)
                                    .range(-25.0..=0.0)
                                    .speed(0.5)
                                    .suffix(" °C"),
                            );
                            ui.end_row();
                            ui.label(t("Flow temperature"));
                            ui.add(
                                egui::DragValue::new(&mut i.t_flow)
                                    .range(25.0..=60.0)
                                    .speed(0.5)
                                    .suffix(" °C"),
                            );
                            ui.end_row();
                            ui.label(t("Building mass (f_HL)"));
                            ui.horizontal(|ui| {
                                let was = i.mass;
                                egui::ComboBox::from_id_salt("heat.source.mass")
                                    .width(220.0)
                                    .selected_text(mass_name(i.mass))
                                    .show_ui(ui, |ui| {
                                        for m in Mass::ALL {
                                            ui.selectable_value(&mut i.mass, Some(m), mass_name(Some(m)));
                                        }
                                    });
                                if i.mass != was {
                                    i.f_hl = i
                                        .mass
                                        .and_then(|m| hpsizing::f_hl_of(&tables_of(self.doc.model()), m))
                                        .unwrap_or(1.0);
                                }
                                ui.label(format!("f_HL = {}", num(i.f_hl, 2)));
                            });
                            ui.end_row();
                            ui.label(t("People (hot water)"));
                            ui.add(egui::DragValue::new(&mut i.persons).range(0.0..=200.0));
                            ui.end_row();
                            ui.label(t("Hot water preparation"));
                            egui::ComboBox::from_id_salt("heat.source.dhw")
                                .width(220.0)
                                .selected_text(if i.semi {
                                    t("semi-storage (STN EN 15450, solution 2)")
                                } else {
                                    t("storage (STN EN 15450, solution 1)")
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut i.semi, false, t("storage (STN EN 15450, solution 1)"));
                                    ui.selectable_value(&mut i.semi, true, t("semi-storage (STN EN 15450, solution 2)"));
                                });
                            ui.end_row();
                            ui.label(t("Hot water cylinder"));
                            ui.horizontal(|ui| {
                                if let Some(l) = heat::tank_litres(c.kind) {
                                    ui.label(format!("{} l ({})", num(l, 0), t("the indoor unit's tank")));
                                } else {
                                    let mut v = hpsizing::cylinder(i);
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut v)
                                                .range(0.0..=3000.0)
                                                .fixed_decimals(0)
                                                .suffix(" l"),
                                        )
                                        .changed()
                                    {
                                        i.cyl_l = Some(v);
                                    }
                                    if i.cyl_l.is_some()
                                        && ui
                                            .button(format!(
                                                "{}: {} l",
                                                t("As needed"),
                                                num(hpsizing::cylinder_needed(i), 0)
                                            ))
                                            .clicked()
                                    {
                                        i.cyl_l = None;
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label(t("Cylinder set temperature θ_set"));
                            ui.add(egui::DragValue::new(&mut i.t_set).range(40.0..=70.0).speed(0.5).suffix(" °C"));
                            ui.end_row();
                            ui.label(t("Cold water θ_cw"));
                            ui.add(egui::DragValue::new(&mut i.t_cw).range(5.0..=20.0).speed(0.5).suffix(" °C"));
                            ui.end_row();
                            if i.semi {
                                ui.label(t("Draw-off profile (STN EN 15450 annex E)"));
                                let profiles = hpsizing::dhw_profiles(&tables_of(self.doc.model()));
                                let name = profiles
                                    .iter()
                                    .find(|p| p.table == i.profile)
                                    .map_or_else(|| t("typed by hand"), |p| format!("E.{} {}", p.table, p.name));
                                egui::ComboBox::from_id_salt("heat.source.profile")
                                    .width(260.0)
                                    .selected_text(name)
                                    .show_ui(ui, |ui| {
                                        if ui.selectable_label(i.profile == 0, t("typed by hand")).clicked() {
                                            i.profile = 0;
                                        }
                                        for p in &profiles {
                                            if ui
                                                .selectable_label(
                                                    i.profile == p.table,
                                                    format!("E.{} {}", p.table, p.name),
                                                )
                                                .clicked()
                                            {
                                                hpsizing::take_profile(i, p);
                                            }
                                        }
                                    });
                                ui.end_row();
                                let mut typed = false;
                                ui.label(t("Critical period's hot water Q_DP (at 60 °C)"));
                                ui.horizontal(|ui| {
                                    typed |= ui
                                        .add(egui::DragValue::new(&mut i.q_dp).range(0.0..=200.0).speed(0.05).suffix(" kWh"))
                                        .changed();
                                    ui.label(t("in"));
                                    typed |= ui
                                        .add(egui::DragValue::new(&mut i.t_dp).range(0.1..=24.0).speed(0.1).suffix(" h"))
                                        .changed();
                                });
                                ui.end_row();
                                ui.label(t("Second reference period (0 h = none)"));
                                ui.horizontal(|ui| {
                                    typed |= ui
                                        .add(egui::DragValue::new(&mut i.q_dp2).range(0.0..=200.0).speed(0.05).suffix(" kWh"))
                                        .changed();
                                    ui.label(t("in"));
                                    typed |= ui
                                        .add(egui::DragValue::new(&mut i.t_dp2).range(0.0..=24.0).speed(0.1).suffix(" h"))
                                        .changed();
                                });
                                ui.end_row();
                                if typed {
                                    i.profile = 0;
                                }
                            } else {
                                ui.label(t("Hours the heat pump heats the cylinder"));
                                ui.add(egui::DragValue::new(&mut i.heat_h).range(0.5..=24.0).speed(0.1).suffix(" h"));
                                ui.end_row();
                            }
                            ui.label(t("Cylinder heat loss Q_l,s"));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::DragValue::new(&mut i.loss_kwh)
                                        .range(0.0..=10.0)
                                        .speed(0.05)
                                        .suffix(" kWh/24 h"),
                                );
                                let tab = hpsizing::cylinder_loss_of(
                                    &tables_of(self.doc.model()),
                                    hpsizing::cylinder(i),
                                );
                                if let Some(l) = tab.filter(|l| (l - i.loss_kwh).abs() > 1e-9) {
                                    if ui
                                        .button(format!("{}: {}", t("Highest by STN EN 15450 tab. 5"), num(l, 2)))
                                        .clicked()
                                    {
                                        i.loss_kwh = l;
                                    }
                                }
                            });
                            ui.end_row();
                            ui.label(t("Supply blocked (heating, VDI 4645)"));
                            ui.add(
                                egui::DragValue::new(&mut i.block_h)
                                    .range(0.0..=8.0)
                                    .speed(0.1)
                                    .suffix(" h"),
                            );
                            ui.end_row();
                            ui.label(t("Bivalence point aimed at"));
                            ui.add(
                                egui::DragValue::new(&mut i.t_biv)
                                    .range(-20.0..=5.0)
                                    .speed(0.5)
                                    .suffix(" °C"),
                            );
                            ui.end_row();
                        }
                        ui.label(t("Size"));
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("heat.source.size")
                                .selected_text(format!("{} {}", c.size, c.kind.unit()))
                                .show_ui(ui, |ui| {
                                    for s in c.kind.sizes() {
                                        ui.selectable_value(
                                            &mut c.size,
                                            *s,
                                            format!("{s} {}", c.kind.unit()),
                                        );
                                    }
                                });
                            if hp {
                                let s = hpsizing::recommend_of(curve_kind(c.kind), &c.input);
                                if ui
                                    .button(format!("{}: {s} kW", t("By the bivalence point")))
                                    .clicked()
                                {
                                    pick = Some(s);
                                }
                            } else if boiler {
                                let s = c.kind.pick(c.input.heat_load);
                                if ui
                                    .button(format!("{}: {s} kW", t("By the heat load")))
                                    .clicked()
                                {
                                    pick = Some(s);
                                }
                            }
                        });
                        ui.end_row();
                    });
                if let Some(s) = pick {
                    c.size = s;
                }
                if hp {
                    let ck = curve_kind(c.kind);
                    let r = hpsizing::size(&c.input, &heat::curve_of(ck, c.size, c.input.t_flow));
                    let biv = match r.t_biv {
                        Some(tb) => format!("{} {} °C", t("bivalence point"), num(tb, 1)),
                        None => t("covers the need on its own (monovalent)"),
                    };
                    ui.label(format!(
                        "{} {} kW · {} {} kW · {} · {} {} kW",
                        t("Output at θe"),
                        num(r.q_te, 1),
                        t("need"),
                        num(r.need_te, 1),
                        biv,
                        t("electric heating"),
                        num(r.backup, 1),
                    ));
                    if let Some(bk) =
                        heat::backup_of(ck, c.size).filter(|bk| r.backup > bk + 1e-9)
                    {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!(
                                "{} ({} kW).",
                                t("The indoor unit's electric heater does not cover the rest"),
                                num(bk, 0)
                            ),
                        );
                    }
                    // the sizes with a catalogue curve down to A-7 that
                    // reach the bivalence point aimed at: none, say so
                    let best = hpsizing::recommend_of(ck, &c.input);
                    let rb = hpsizing::size(&c.input, &heat::curve_of(ck, best, c.input.t_flow));
                    if let Some(tb) = rb.t_biv.filter(|tb| *tb > c.input.t_biv + 1e-9) {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!(
                                "{} {} °C: {} {best} kW {} {} °C. {}",
                                t("No kit with the catalogue's output down to A-7 reaches the bivalence point aimed at"),
                                num(c.input.t_biv, 1),
                                t("the largest,"),
                                t("crosses the need at"),
                                num(tb, 1),
                                if ck == HeatKind::HpOutdoor {
                                    t("The 12 and 16 kW kits (H) have only their A7 output in the catalogue, so they cannot be sized by the bivalence point.")
                                } else {
                                    String::new()
                                },
                            ),
                        );
                    }
                    let i = &c.input;
                    ui.label(format!(
                        "{} {} l ({} {} l) · Φ_DHW {} kW · f_HL {}",
                        t("Hot water: cylinder"),
                        num(hpsizing::cylinder(i), 0),
                        t("needed"),
                        num(hpsizing::cylinder_needed(i), 0),
                        num(hpsizing::dhw_kw(i), 2),
                        num(i.f_hl, 2),
                    ));
                    if i.mass.is_none() {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("Pick the building's mass (STN EN 15450 tab. 4): until then f_HL = 1,00."),
                        );
                    } else if i
                        .mass
                        .is_some_and(|m| hpsizing::f_hl_of(&tables_of(self.doc.model()), m).is_none()) {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("Table 4 of STN EN 15450 is not loaded (parameter tables): f_HL = 1,00."),
                        );
                    }
                    if i.semi && i.persons > 0.0 && i.q_dp <= 0.0 {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("Pick the draw-off profile or enter the critical period's hot water Q_DP and its length t_DP (STN EN 15450 annex E)."),
                        );
                    }
                    if i.persons > 0.0 && i.loss_kwh <= 0.0 {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("Enter the cylinder's heat loss (maker's data or STN EN 15450 tab. 5)."),
                        );
                    }
                    if hpsizing::cylinder(i) + 0.5 < hpsizing::cylinder_needed(i) {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            t("The cylinder is smaller than the volume STN EN 15450 4.4.3.2 asks."),
                        );
                    }
                    diagram(ui, &c.input, ck, c.size);
                    ui.weak("STN EN 12831-1 · STN EN 15450 (4.2 vz. 1, tab. 4, 4.4.3)");
                }
                ui.separator();
                let u = heat::describe(c.kind, c.size);
                ui.label(egui::RichText::new(&u.name).strong());
                // all of it in sight: the window scrolls, no short box of its
                // own inside it (George 2026-12-15)
                ui.scope(|ui| {
                        egui::Grid::new("heat.source.params")
                            .num_columns(2)
                            .striped(true)
                            .spacing([14.0, 3.0])
                            .show(ui, |ui| {
                                for (k, v) in &u.params {
                                    ui.label(k);
                                    ui.label(v);
                                    ui.end_row();
                                }
                                for port in &u.ports {
                                    ui.weak(port.name);
                                    ui.weak(if port.dn > 0 {
                                        format!("{} DN {}", port.code, port.dn)
                                    } else {
                                        port.code.to_string()
                                    });
                                    ui.end_row();
                                }
                            });
                    });
                ui.weak(t(if c.kind.is_midea() {
                    "Midea M thermal Arctic split: the maker's catalogue values (maximum heating capacity, EN 14511) down to -25 °C; between the table's points the output is interpolated in a line."
                } else if hp {
                    "Panasonic Aquarea bi-bloc J and H, all-in-one J: the maker's catalogue values. Under A-7 the catalogue prints no output: it is held at A-7."
                } else {
                    "Usual values of the market's ranges, to design with: replace them with the maker's once the product is chosen."
                }));
                ui.add_space(4.0);
                if ui.button(t("Place it")).clicked() {
                    place = true;
                }
            });
        // kept in the project: by the button, when placing, and when the
        // window closes with something changed since it opened or with
        // what the project keeps grown out of date (a unit placed since)
        let changed = self.heat_source_opened.as_ref() != Some(&c)
            || creabim_core::results::settings_of::<Kept>(self.doc.model(), CALC).is_some();
        if !written && (write_now || place || (!open && changed)) {
            self.write_results_said(set);
            self.memo.forget("heat_source");
        }
        if !open {
            self.heat_source_opened = None;
        }
        if place {
            // the indoor unit first, then its outdoor one; the windows
            // out of the way meanwhile (crate::app::heatplace)
            let size = c.kind.size(c.size);
            let mi = self.midea_indoor(size);
            let units = super::heatplace::pair(c.kind, c.size, mi);
            self.heat_place_start(ctx, &units);
        }
        self.heat_source = if open { Some(c) } else { None };
    }
}
