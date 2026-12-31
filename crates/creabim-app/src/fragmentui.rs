//! Table 30 of ISOVER Fragment's Projektové hodnotenie ("Potreba
//! primárnej energie budovy"): Fragment works out the energy need of the
//! heating and the hot water itself (from the municipality, by its
//! monthly method), so this window takes those two numbers as Fragment
//! shows them and says what goes into which column for the heat source
//! of the model, by Fragment's own factors
//! ([`creabim_geom::fragment::Generator`]).

use super::heatsourceui::DesignedPump;
use super::CreaBimApp;
use creabim_geom::fragment::{
    generators, rating, stove, table30_row, Generator, Stove, StoveFuel, VentRating,
    PRIMARY_ELECTRICITY, PRIMARY_WOOD,
};
use eframe::egui::{self, Vec2};

/// What the window is given.
#[derive(Clone, Debug, PartialEq)]
pub struct Table30 {
    /// The needs Fragment shows in its column "Potreba energie",
    /// kWh/(m²·a).
    pub heating: f64,
    pub water: f64,
    pub heat_by: Generator,
    pub heat_factor: f64,
    pub water_by: Generator,
    pub water_factor: f64,
    /// The heated floor area A_b, m² (as the export gives it Fragment).
    pub area: f64,
    /// The recuperation fans' power input, W, and the hours they run a
    /// year: row "Chladenie a vetranie".
    pub fan_w: f64,
    pub fan_hours: f64,
    /// Cooling: energy need, kWh/(m²·a), and the cooling unit's factor
    /// (SEER): row "Chladenie a vetranie", where the kind rates it.
    pub cooling: f64,
    pub cooling_factor: f64,
    /// The cooled and forced-ventilated rooms make up at least 80 % of
    /// the floor area (vyhl. 364/2012, príloha 3, pozn. b)).
    pub cooled_80: bool,
    /// Lighting: electricity, kWh/(m²·a), where the kind rates it.
    pub lighting: f64,
    /// Electricity from photovoltaics made on site and used in the
    /// building, kWh/a (vyhl. 385/2026 Z. z., príloha 3, pozn. z)).
    pub pv_kwh: f64,
    /// Fragment's building kind (druh budovy, [`creabim_geom::fragment::building_kind`]):
    /// 0 family house, 1 block of flats, 2 offices ….
    pub kind: i64,
    /// A stove beside the heat source (George 2026-12-30).
    pub stove: Option<Stove>,
    /// The designed heat pump (George 2026-12-30): its own seasonal factors
    /// instead of the decree's averages (vyhl. 385/2026, príloha 2, pozn.
    /// j): "použije sa SPF určené pre zabudované tepelné čerpadlo").
    pub pump: Option<DesignedPump>,
}

fn air_water(g: Generator) -> bool {
    matches!(
        g,
        Generator::HpAirWaterLowTemp | Generator::HpAirWaterRadiators
    )
}

/// What the table's rows come to, kWh/(m²·a).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Balance {
    /// Electricity: heating, hot water, cooling and ventilation, lighting,
    /// less the photovoltaics.
    pub electricity: [f64; 4],
    /// Ambient energy: heating, hot water.
    pub ambient: [f64; 2],
    /// Heating need the stove covers, and the energy in its wood.
    pub stove_heat: f64,
    pub wood: f64,
    /// Photovoltaics taken off.
    pub pv: f64,
}

impl Balance {
    pub fn of(c: &Table30) -> Self {
        let (stove_heat, wood) = stove_split(c);
        let (electricity, pv) = electricity(c);
        Self {
            electricity,
            ambient: [
                table30_row(c.heating - stove_heat, c.heat_by, c.heat_factor).1,
                table30_row(c.water, c.water_by, c.water_factor).1,
            ],
            stove_heat,
            wood,
            pv,
        }
    }

    /// Primary energy, total and non-renewable.
    pub fn primary(&self) -> (f64, f64) {
        let el: f64 = self.electricity.iter().sum();
        (
            el * PRIMARY_ELECTRICITY.total + self.wood * PRIMARY_WOOD.total,
            el * PRIMARY_ELECTRICITY.non_renewable + self.wood * PRIMARY_WOOD.non_renewable,
        )
    }
}

/// The heating need the stove covers and the energy in its wood.
fn stove_split(c: &Table30) -> (f64, f64) {
    c.stove.map_or((0.0, 0.0), |s| s.split(c.heating, c.area))
}

impl Table30 {
    /// Whether forced ventilation and cooling count: vyhl. 364/2012 Z. z.
    /// v znení 385/2026 Z. z., príloha 3, table C "Nútené vetranie a
    /// chladenie": rodinné domy and bytové domy "nehodnotí sa" (the fans'
    /// electricity goes into no indicator; heat recovery only lowers the
    /// heating need, through Fragment's ventilation inputs); a rated kind
    /// only when cooled and forced-ventilated rooms are ≥ 80 % of the floor
    /// area (pozn. b)).
    pub fn ventilation_rated(&self) -> bool {
        match rating(self.kind).ventilation {
            VentRating::NotRated => false,
            VentRating::NoScale => true,
            VentRating::Rated => self.cooled_80,
        }
    }

    /// Take the designed heat pump's own factors, where the rows are by an
    /// air-to-water heat pump and the maker prints them.
    pub fn with_pump(mut self, pump: Option<DesignedPump>) -> Self {
        self.pump = pump;
        self.use_pump();
        self
    }

    pub fn use_pump(&mut self) {
        if let Some(v) = self.pump_heating() {
            self.heat_factor = v;
        }
        if let Some(v) = self.pump_water() {
            self.water_factor = v;
        }
    }

    fn pump_heating(&self) -> Option<f64> {
        self.pump
            .filter(|_| air_water(self.heat_by))
            .and_then(|p| p.heating)
    }

    fn pump_water(&self) -> Option<f64> {
        self.pump
            .filter(|_| air_water(self.water_by))
            .and_then(|p| p.water)
    }

    /// Table D "Osvetlenie": not for rodinné and bytové domy.
    pub fn lighting_rated(&self) -> bool {
        rating(self.kind).lighting
    }
}

/// What the rows' electricity comes to, kWh/(m²·a): heating, hot water,
/// cooling and ventilation, lighting, each less the on-site photovoltaics
/// used up in that order, and the photovoltaics counted. A row the
/// building kind does not rate is 0.
pub fn electricity(c: &Table30) -> ([f64; 4], f64) {
    let (he, _) = table30_row(c.heating - stove_split(c).0, c.heat_by, c.heat_factor);
    let (we, _) = table30_row(c.water, c.water_by, c.water_factor);
    let ve = if c.ventilation_rated() {
        let fans = if c.area > 0.0 {
            c.fan_w * c.fan_hours / 1000.0 / c.area
        } else {
            0.0
        };
        let cool = if c.cooling_factor > 0.0 {
            c.cooling / c.cooling_factor
        } else {
            0.0
        };
        fans + cool
    } else {
        0.0
    };
    let le = if c.lighting_rated() { c.lighting } else { 0.0 };
    let mut pv = if c.area > 0.0 { c.pv_kwh / c.area } else { 0.0 };
    let used = pv;
    let mut rows = [he, we, ve, le];
    for r in rows.iter_mut() {
        let take = pv.min(*r);
        *r -= take;
        pv -= take;
    }
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    (rows.map(round), round(used - pv))
}

impl Table30 {
    /// With the heat source the model holds.
    pub fn of(model: &creabim_core::Model) -> Self {
        let (h, w) = generators(model);
        let heat_by = h.unwrap_or(Generator::HpAirWaterLowTemp);
        let water_by = w.unwrap_or(Generator::Electric);
        let env = creabim_geom::fragment::envelope(model);
        let use_ = model
            .project_info()
            .map(|(_, p)| p.building_use.clone())
            .unwrap_or_default();
        let area = env.storeys.iter().map(|s| s.area).sum();
        Self {
            heating: 0.0,
            water: 0.0,
            heat_by,
            heat_factor: heat_by.factor(),
            water_by,
            water_factor: water_by.factor(),
            area,
            fan_w: creabim_services::recuperation::recovery(model)
                .fan_w
                .unwrap_or(0.0),
            fan_hours: 8760.0,
            cooling: 0.0,
            cooling_factor: 3.0,
            cooled_80: true,
            lighting: 0.0,
            pv_kwh: 0.0,
            kind: creabim_geom::fragment::building_kind(&use_),
            stove: stove(model, area),
            pump: None,
        }
    }
}

fn generator_combo(ui: &mut egui::Ui, id: &str, g: &mut Generator, factor: &mut f64) {
    egui::ComboBox::from_id_salt(id)
        .width(360.0)
        .selected_text(g.label())
        .show_ui(ui, |ui| {
            for k in Generator::ALL {
                if ui.selectable_label(*g == k, k.label()).clicked() && *g != k {
                    *g = k;
                    *factor = k.factor();
                }
            }
        });
}

/// Where the heat pump's factors come from.
fn pump_note(ui: &mut egui::Ui, c: &mut Table30) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let Some(p) = c.pump else {
        return;
    };
    let (h, w) = (c.pump_heating(), c.pump_water());
    if h.is_none() && w.is_none() {
        if air_water(c.heat_by) {
            ui.weak(t(
                "The catalogue has no seasonal factor of the designed heat pump: the decree's average stands; type the maker's.",
            ));
        }
        return;
    }
    let mut line = format!("{} {} kW:", t("Heat pump of the design,"), p.size);
    if let Some(v) = h {
        line += &format!(
            " {} {} ({} {} °C, EN 14825)",
            t("heating"),
            num(v, 2),
            t("flow"),
            num(p.t_flow, 0)
        );
    }
    if let Some(v) = w {
        let sep = if h.is_some() { "," } else { "" };
        line += &format!("{sep} {} {} (EN 16147)", t("hot water"), num(v, 2));
    } else if air_water(c.water_by) {
        line += &format!(
            "; {}",
            t("hot water: the maker prints none, the decree's average")
        );
    }
    ui.label(line);
    let used = h.is_none_or(|v| v == c.heat_factor) && w.is_none_or(|v| v == c.water_factor);
    if !used
        && ui
            .button(t("Use the designed heat pump's factors"))
            .clicked()
    {
        c.use_pump();
    }
    ui.weak(t(
        "The decree allows the built-in heat pump's own seasonal factor instead of the average (vyhl. 385/2026, annex 2, note j)); keep the maker's data sheet for the certificate.",
    ));
}

/// The stove's inputs, and what of it counts.
fn stove_rows(ui: &mut egui::Ui, c: &mut Table30) {
    let t = crate::i18n::tr;
    let num = crate::i18n::num;
    let mut on = c.stove.is_some();
    if ui
        .checkbox(&mut on, t("Stove for solid fuel beside the heat source"))
        .changed()
    {
        c.stove = on.then(|| Stove::new(c.area));
    }
    let area = c.area;
    let heating = c.heating;
    let Some(s) = &mut c.stove else {
        return;
    };
    egui::Grid::new("fragment.table30.stove")
        .num_columns(2)
        .spacing([14.0, 6.0])
        .show(ui, |ui| {
            ui.label(t("Stove: fuel"));
            egui::ComboBox::from_id_salt("fragment.stove.fuel")
                .selected_text(s.fuel.label())
                .show_ui(ui, |ui| {
                    for f in StoveFuel::ALL {
                        if ui.selectable_label(s.fuel == f, f.label()).clicked() && s.fuel != f {
                            // a typed efficiency of the maker stays
                            if s.efficiency == s.fuel.efficiency() {
                                s.efficiency = f.efficiency();
                            }
                            s.fuel = f;
                        }
                    }
                });
            ui.end_row();
            ui.label(t("Stove: heat input"));
            ui.add(
                egui::DragValue::new(&mut s.input_kw)
                    .range(0.0..=100.0)
                    .speed(0.1)
                    .suffix(" kW"),
            );
            ui.end_row();
            ui.label(t("Stove: efficiency"));
            let mut eta = s.efficiency * 100.0;
            if ui
                .add(
                    egui::DragValue::new(&mut eta)
                        .range(10.0..=100.0)
                        .speed(0.5)
                        .suffix(" %"),
                )
                .on_hover_text(t(
                    "From the maker's data sheet; 70 % logs and 86 % pellets are the decree's values for boilers (annex 2).",
                ))
                .changed()
            {
                s.efficiency = eta / 100.0;
            }
            ui.end_row();
            ui.label(t("Stove: share of the heating need"));
            let mut share = s.share * 100.0;
            if ui
                .add(
                    egui::DragValue::new(&mut share)
                        .range(0.0..=100.0)
                        .speed(0.5)
                        .suffix(" %"),
                )
                .changed()
            {
                s.share = share / 100.0;
            }
            ui.end_row();
            ui.label(t("Part of the built-in heating (water jacket)"));
            ui.checkbox(&mut s.built_in, "");
            ui.end_row();
            if !s.built_in {
                ui.label(t("Floor area the stove heats"));
                ui.add(
                    egui::DragValue::new(&mut s.area)
                        .range(0.0..=100000.0)
                        .speed(0.1)
                        .suffix(" m²"),
                );
                ui.end_row();
            }
        });
    let (heat, wood) = s.split(heating, area);
    let mut line = format!(
        "{} {} % = {} kWh/(m²a), {} {} kWh/(m²a)",
        t("Counted from the stove:"),
        num(s.counted_share(area) * 100.0, 1),
        num(heat, 3),
        t("energy in the wood"),
        num(wood, 3)
    );
    if wood > 0.0 {
        line += &format!(", {} kg/a", num(wood * area / s.fuel.calorific(), 0));
    }
    if let Some(h) = s.hours(wood, area) {
        line += &format!(", {} {} h/a", t("at full input about"), num(h, 0));
    }
    ui.weak(line);
    if !s.built_in {
        ui.weak(t(
            "Outside the built-in heating it counts only for the area it heats and up to 20 % of the yearly heating need (vyhl. 385/2026, annex 3, note g)); the note names a warm-air fireplace, a stove is taken the same way.",
        ));
    }
}

impl CreaBimApp {
    pub(super) fn open_table30(&mut self) {
        let mut c = Table30::of(self.doc.model()).with_pump(self.designed_heat_pump());
        // dev shots: the needs typed in ("108.92,15.27")
        if let Ok(v) = std::env::var("CREABIM_SHOT_TABLE30") {
            let n: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (c.heating, c.water) = (
                n.first().copied().unwrap_or(0.0),
                n.get(1).copied().unwrap_or(0.0),
            );
        }
        // dev shots: a stove ("6,0.8,0.2,60" = kW, η, share, m²)
        if let Ok(v) = std::env::var("CREABIM_SHOT_STOVE") {
            let n: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if let [input_kw, efficiency, share, area] = n[..] {
                c.stove = Some(Stove {
                    input_kw,
                    efficiency,
                    share,
                    area,
                    ..Stove::new(c.area)
                });
            }
        }
        self.table30 = Some(c);
    }

    /// The window, while it is open.
    pub(super) fn table30_window(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.table30.clone() else {
            return;
        };
        let t = crate::i18n::tr;
        let num = crate::i18n::num;
        let mut open = true;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Table 30 for ISOVER Fragment"))
            .id(egui::Id::new("fragment.table30"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(300.0, 220.0))
            .default_size(crate::app::shell::at_least(Vec2::new(600.0, 420.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.label(t(
                    "Type the energy need Fragment shows in table 30 (column Potreba energie), after CALC.",
                ));
                ui.add_space(4.0);
                egui::Grid::new("fragment.table30.in")
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(t("Heating: energy need"));
                        ui.add(
                            egui::DragValue::new(&mut c.heating)
                                .range(0.0..=2000.0)
                                .speed(0.1)
                                .suffix(" kWh/(m²a)"),
                        );
                        ui.end_row();
                        ui.label(t("Heating: made by"));
                        generator_combo(ui, "fragment.heat.by", &mut c.heat_by, &mut c.heat_factor);
                        ui.end_row();
                        ui.label(t("Heating: factor"));
                        ui.add(
                            egui::DragValue::new(&mut c.heat_factor)
                                .range(0.5..=8.0)
                                .speed(0.01),
                        );
                        ui.end_row();
                        ui.label(t("Hot water: energy need"));
                        ui.add(
                            egui::DragValue::new(&mut c.water)
                                .range(0.0..=500.0)
                                .speed(0.1)
                                .suffix(" kWh/(m²a)"),
                        );
                        ui.end_row();
                        ui.label(t("Hot water: made by"));
                        generator_combo(ui, "fragment.water.by", &mut c.water_by, &mut c.water_factor);
                        ui.end_row();
                        ui.label(t("Hot water: factor"));
                        ui.add(
                            egui::DragValue::new(&mut c.water_factor)
                                .range(0.5..=8.0)
                                .speed(0.01),
                        );
                        ui.end_row();
                    });
                pump_note(ui, &mut c);
                ui.weak(t(
                    "Factors from vyhl. 385/2026, annex 2; a heat pump maker's SPF or SCOP may replace them.",
                ));
                ui.add_space(4.0);
                egui::Grid::new("fragment.table30.more")
                    .num_columns(2)
                    .spacing([14.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(t("Heated floor area A_b"));
                        ui.add(
                            egui::DragValue::new(&mut c.area)
                                .range(0.0..=100000.0)
                                .speed(0.1)
                                .suffix(" m²"),
                        );
                        ui.end_row();
                        if rating(c.kind).ventilation == VentRating::Rated {
                            ui.label(t("Cooled and forced-ventilated rooms ≥ 80 % of the floor area"));
                            ui.checkbox(&mut c.cooled_80, "");
                            ui.end_row();
                        }
                        if c.ventilation_rated() {
                            ui.label(t("Recuperation fans: power input"));
                            ui.add(
                                egui::DragValue::new(&mut c.fan_w)
                                    .range(0.0..=10000.0)
                                    .speed(0.5)
                                    .suffix(" W"),
                            );
                            ui.end_row();
                            ui.label(t("Recuperation fans: hours a year"));
                            ui.add(
                                egui::DragValue::new(&mut c.fan_hours)
                                    .range(0.0..=8760.0)
                                    .speed(10.0)
                                    .suffix(" h/a"),
                            );
                            ui.end_row();
                            ui.label(t("Cooling: energy need"));
                            ui.add(
                                egui::DragValue::new(&mut c.cooling)
                                    .range(0.0..=2000.0)
                                    .speed(0.1)
                                    .suffix(" kWh/(m²a)"),
                            );
                            ui.end_row();
                            ui.label(t("Cooling: factor (SEER)"));
                            ui.add(
                                egui::DragValue::new(&mut c.cooling_factor)
                                    .range(0.5..=15.0)
                                    .speed(0.01),
                            );
                            ui.end_row();
                        }
                        if c.lighting_rated() {
                            ui.label(t("Lighting: electricity"));
                            ui.add(
                                egui::DragValue::new(&mut c.lighting)
                                    .range(0.0..=1000.0)
                                    .speed(0.1)
                                    .suffix(" kWh/(m²a)"),
                            );
                            ui.end_row();
                        }
                        ui.label(t("Photovoltaics made on site and used in the building"));
                        ui.add(
                            egui::DragValue::new(&mut c.pv_kwh)
                                .range(0.0..=1000000.0)
                                .speed(5.0)
                                .suffix(" kWh/a"),
                        );
                        ui.end_row();
                    });
                stove_rows(ui, &mut c);
                ui.weak(t(
                    "Photovoltaics: only what the building itself uses counts, worked out hour by hour or by month with an hourly correction (vyhl. 385/2026, annex 4, step 9; annex 3, note z)); electricity sent to the grid does not lower the primary energy.",
                ));
                ui.separator();
                let b = Balance::of(&c);
                let ([ha, wa], [he, we, ve, le], pv) = (b.ambient, b.electricity, b.pv);
                let kind = rating(c.kind);
                ui.label(format!("{} {}", t("Building kind:"), kind.name));
                egui::Grid::new("fragment.table30.out")
                    .num_columns(4)
                    .striped(true)
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        ui.strong(t("Row"));
                        ui.strong(t("Elektrická energia"));
                        ui.strong(t("Drevo"));
                        ui.strong(t("Energetický nosič n (energia prostredia – TČ)"));
                        ui.end_row();
                        for (row, e, w, a, rated) in [
                            ("Vykurovanie", he, b.wood, ha, true),
                            ("Príprava teplej vody", we, 0.0, wa, true),
                            ("Chladenie a vetranie", ve, 0.0, 0.0, c.ventilation_rated()),
                            ("Osvetlenie", le, 0.0, 0.0, c.lighting_rated()),
                        ] {
                            ui.label(row);
                            if rated {
                                ui.label(egui::RichText::new(num(e, 3)).strong());
                                ui.label(egui::RichText::new(num(w, 3)).strong());
                                ui.label(egui::RichText::new(num(a, 3)).strong());
                            } else {
                                ui.label(egui::RichText::new(num(0.0, 3)).strong());
                                ui.label(egui::RichText::new(num(0.0, 3)).strong());
                                ui.weak(t("not rated – 0"));
                            }
                            ui.end_row();
                        }
                    });
                ui.weak(t("Every other column of these rows: 0."));
                match kind.ventilation {
                    VentRating::NotRated => {
                        ui.weak(t(
                            "Family houses and blocks of flats: forced ventilation, cooling and lighting are not rated (vyhl. 364/2012 Z. z. as amended by 385/2026 Z. z., annex 3, tables C and D: nehodnotí sa). Leave rows Chladenie a vetranie and Osvetlenie at 0 in every column; heat recovery counts only through the heating need (ventilation inputs of the export).",
                        ));
                    }
                    VentRating::Rated if !c.cooled_80 => {
                        ui.weak(t(
                            "Cooled and forced-ventilated rooms under 80 % of the floor area: cooling and ventilation are not rated (vyhl. 364/2012 as amended by 385/2026, annex 3, note b)).",
                        ));
                    }
                    _ => {}
                }
                if pv > 0.0 {
                    ui.weak(format!(
                        "{} {} kWh/(m²a)",
                        t("Photovoltaics taken off the electricity:"),
                        num(pv, 3)
                    ));
                }
                let (qp, non_renewable) = b.primary();
                let class = kind.class(qp);
                let color = if qp <= kind.a() {
                    egui::Color32::from_rgb(40, 140, 60)
                } else {
                    egui::Color32::from_rgb(190, 60, 40)
                };
                ui.label(
                    egui::RichText::new(format!(
                        "{} {} kWh/(m²a) – {} {class} ({} A0 ≤ {}, A ≤ {}, A1 ≤ {})",
                        t("Total primary energy:"),
                        num(qp, 3),
                        t("class"),
                        kind.name,
                        num(kind.a0(), 0),
                        num(kind.a(), 0),
                        num(kind.limits[3], 0)
                    ))
                    .strong()
                    .color(color),
                );
                ui.label(format!(
                    "{} {} kWh/(m²a) – {} {}",
                    t("of it non-renewable:"),
                    num(non_renewable, 3),
                    t("class"),
                    kind.class(non_renewable)
                ));
                ui.weak(t(
                    "The decree disagrees with itself: § 2 (1) rates the total primary energy, annex 4 step 14 and annex 5 note 14 the non-renewable one. The total one is the stricter; ask the energy assessor which the certificate takes. A0+ also needs 20 % more renewable energy made on site than the building uses.",
                ));
                if c.stove.is_some() {
                    let without = Balance::of(&Table30 {
                        stove: None,
            pump: None,
                        ..c.clone()
                    })
                    .primary();
                    ui.weak(format!(
                        "{} {} kWh/(m²a) – {} {}; {} {} – {} {}",
                        t("Without the stove:"),
                        num(without.0, 3),
                        t("class"),
                        kind.class(without.0),
                        t("of it non-renewable:"),
                        num(without.1, 3),
                        t("class"),
                        kind.class(without.1)
                    ));
                }
                ui.weak(t(
                    "Factors and classes by vyhl. 364/2012 Z. z. as amended by 385/2026 Z. z., in force from 1. 1. 2027: electricity 2,756, wood 1,001. Fragment may still compute with electricity 2,2 and show another number.",
                ));
            });
        self.table30 = if open { Some(c) } else { None };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RD Baláž (2026-12-04): A_b 148,532 m², heating 69,637 and hot water
    /// 11,45 kWh/(m²·a) by an air-to-water heat pump, factor 2,9 → qp
    /// 61,512 in Fragment; a pair of room units (2 × 8,5 W all year) and
    /// 600 kWh/a of photovoltaics used in the house.
    #[test]
    fn ventilation_and_photovoltaics_go_into_the_electricity() {
        let mut c = Table30 {
            heating: 69.637,
            water: 11.45,
            heat_by: Generator::HpAirWaterLowTemp,
            heat_factor: 2.9,
            water_by: Generator::HpAirWaterLowTemp,
            water_factor: 2.9,
            area: 148.532,
            fan_w: 0.0,
            fan_hours: 8760.0,
            cooling: 0.0,
            cooling_factor: 3.0,
            cooled_80: true,
            lighting: 0.0,
            pv_kwh: 0.0,
            kind: 2,
            stove: None,
            pump: None,
        };
        let ([he, we, ve, _], pv) = electricity(&c);
        assert_eq!((he, we, ve, pv), (24.013, 3.948, 0.0, 0.0));
        // (24,013 + 3,948) · 2,756, the non-renewable part · 2,104
        let (qp, nren) = Balance::of(&c).primary();
        assert!((qp - 77.061).abs() < 0.001, "{qp}");
        assert!((nren - 58.830).abs() < 0.001, "{nren}");
        c.fan_w = 17.0;
        c.pv_kwh = 600.0;
        let ([he, we, ve, _], pv) = electricity(&c);
        // 17 W · 8760 h / 148,532 m² = 1,003; 600 / 148,532 = 4,040
        assert_eq!(ve, 1.003);
        assert_eq!(pv, 4.04);
        assert_eq!(he, 19.973);
        assert_eq!(we, 3.948);
        // all the photovoltaics, more than the rows take: no negative row
        c.pv_kwh = 10_000.0;
        let (rows, pv) = electricity(&c);
        assert_eq!(rows, [0.0, 0.0, 0.0, 0.0]);
        assert!(pv < 10_000.0 / 148.532);
    }

    /// George 2026-12-08: RD Baláž showed 5,013 kWh/(m²·a) in row
    /// "Chladenie a vetranie" and qp 59,382 > 54. Family houses and blocks
    /// of flats: forced ventilation and cooling "nehodnotí sa" (vyhl.
    /// 364/2012 Z. z. v znení 385/2026 Z. z., príloha 3) → row 0, qp only
    /// from heating and hot water.
    #[test]
    fn family_houses_and_flats_rate_no_ventilation() {
        let mut c = Table30 {
            heating: 69.637,
            water: 11.45,
            heat_by: Generator::HpAirWaterLowTemp,
            heat_factor: 2.9,
            water_by: Generator::HpAirWaterLowTemp,
            water_factor: 2.9,
            area: 148.532,
            fan_w: 85.0,
            fan_hours: 8760.0,
            cooling: 4.0,
            cooling_factor: 4.0,
            cooled_80: true,
            lighting: 6.0,
            pv_kwh: 0.0,
            kind: 0,
            stove: None,
            pump: None,
        };
        assert!(!c.ventilation_rated() && !c.lighting_rated());
        let ([he, we, ve, le], _) = electricity(&c);
        assert_eq!((ve, le), (0.0, 0.0));
        assert_eq!((he, we), (24.013, 3.948));
        let (qp, _) = Balance::of(&c).primary();
        assert!((qp - 77.061).abs() < 0.001, "{qp}");
        c.kind = 1; // bytový dom
        assert_eq!(electricity(&c).0[2..], [0.0, 0.0]);
        c.kind = 2; // administratívna budova: fans 85 W all year + 4 / 4
        let r = electricity(&c).0;
        assert_eq!((r[2], r[3]), (6.013, 6.0));
        c.cooled_80 = false; // pozn. b): under 80 % → not rated
        assert_eq!(electricity(&c).0[2], 0.0);
        c.kind = 3; // škola: no scale, still counts
        assert!(electricity(&c).0[2] > 6.0);
    }

    /// George 2026-12-30: RD Baláž with a 6 kW wood stove, η 0,8, at the
    /// 20 % of note g): 13,927 of 69,637 from 17,409 in the wood.
    #[test]
    fn a_stove_takes_its_share_off_the_heat_pump() {
        let mut c = Table30 {
            heating: 69.637,
            water: 11.45,
            heat_by: Generator::HpAirWaterLowTemp,
            heat_factor: 2.9,
            water_by: Generator::HpAirWaterLowTemp,
            water_factor: 2.9,
            area: 148.532,
            fan_w: 0.0,
            fan_hours: 8760.0,
            cooling: 0.0,
            cooling_factor: 3.0,
            cooled_80: true,
            lighting: 0.0,
            pv_kwh: 0.0,
            kind: 0,
            stove: Some(Stove {
                efficiency: 0.8,
                ..Stove::new(148.532)
            }),
            pump: None,
        };
        let b = Balance::of(&c);
        assert_eq!((b.stove_heat, b.wood), (13.927, 17.409));
        // (69,637 − 13,927) / 2,9 = 19,210; the rest from the air
        assert_eq!(b.electricity[0], 19.21);
        assert_eq!(b.ambient, [36.5, 7.502]);
        // 23,158 · 2,756 + 17,409 · 1,001: worse than 77,061 without it
        let (qp, nren) = b.primary();
        assert!((qp - 81.250).abs() < 0.001, "{qp}");
        assert!((nren - 48.724).abs() < 0.001, "{nren}");
        // the non-renewable part takes it from A1 to A0
        assert_eq!((rating(0).class(qp), rating(0).class(nren)), ("A1", "A0"));
        c.stove = None;
        assert_eq!(rating(0).class(Balance::of(&c).primary().1), "A1");
    }

    /// George 2026-12-30: the factor of the heat pump from our design.
    #[test]
    fn the_designed_heat_pump_gives_its_own_factors() {
        let model = creabim_core::sample::layered_house();
        let pump = DesignedPump {
            size: 8,
            t_flow: 35.0,
            heating: Some(5.14),
            water: Some(3.02),
        };
        let mut c = Table30::of(&model);
        c.heat_by = Generator::HpAirWaterLowTemp;
        c.water_by = Generator::HpAirWaterRadiators;
        (c.heating, c.water) = (69.637, 11.45);
        c.stove = None;
        c.pv_kwh = 0.0;
        let c = c.with_pump(Some(pump));
        assert_eq!((c.heat_factor, c.water_factor), (5.14, 3.02));
        // 69,637 / 5,14 = 13,548; 11,45 / 3,02 = 3,791; · 2,756
        let (qp, _) = Balance::of(&c).primary();
        assert!((qp - 47.786).abs() < 0.001, "{qp}");
        // water made electrically keeps its own factor
        let mut e = Table30::of(&model);
        e.heat_by = Generator::HpGroundLowTemp;
        e.heat_factor = 3.4;
        e.water_by = Generator::Electric;
        e.water_factor = 0.99;
        let e = e.with_pump(Some(pump));
        assert_eq!((e.heat_factor, e.water_factor), (3.4, 0.99));
    }
}
