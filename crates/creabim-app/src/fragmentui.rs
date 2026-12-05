//! Table 30 of ISOVER Fragment's Projektové hodnotenie ("Potreba
//! primárnej energie budovy"): Fragment works out the energy need of the
//! heating and the hot water itself (from the municipality, by its
//! monthly method), so this window takes those two numbers as Fragment
//! shows them and says what goes into which column for the heat source
//! of the model, by Fragment's own factors
//! ([`creabim_geom::fragment::Generator`]).

use super::CreaBimApp;
use creabim_geom::fragment::{generators, table30_row, Generator, PRIMARY_ELECTRICITY};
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
    /// Electricity from photovoltaics made on site and used in the
    /// building, kWh/a (vyhl. 364/2012 Z. z., príloha 1, pozn. x)).
    pub pv_kwh: f64,
    /// A family house: class A0 is qp ≤ 54 kWh/(m²·a).
    pub family_house: bool,
}

/// What the rows' electricity comes to, kWh/(m²·a): heating, hot water,
/// ventilation, each less the on-site photovoltaics used up in that
/// order, and the photovoltaics counted.
pub fn electricity(c: &Table30) -> ([f64; 3], f64) {
    let (he, _) = table30_row(c.heating, c.heat_by, c.heat_factor);
    let (we, _) = table30_row(c.water, c.water_by, c.water_factor);
    let ve = if c.area > 0.0 {
        c.fan_w * c.fan_hours / 1000.0 / c.area
    } else {
        0.0
    };
    let mut pv = if c.area > 0.0 { c.pv_kwh / c.area } else { 0.0 };
    let used = pv;
    let mut rows = [he, we, ve];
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
        Self {
            heating: 0.0,
            water: 0.0,
            heat_by,
            heat_factor: heat_by.factor(),
            water_by,
            water_factor: water_by.factor(),
            area: env.storeys.iter().map(|s| s.area).sum(),
            fan_w: creabim_services::recuperation::recovery(model)
                .fan_w
                .unwrap_or(0.0),
            fan_hours: 8760.0,
            pv_kwh: 0.0,
            family_house: creabim_geom::fragment::building_kind(&use_) == 0,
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

impl CreaBimApp {
    pub(super) fn open_table30(&mut self) {
        let mut c = Table30::of(self.doc.model());
        // dev shots: the needs typed in ("108.92,15.27")
        if let Ok(v) = std::env::var("CREABIM_SHOT_TABLE30") {
            let n: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            (c.heating, c.water) = (
                n.first().copied().unwrap_or(0.0),
                n.get(1).copied().unwrap_or(0.0),
            );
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
                ui.weak(t(
                    "Factors from Fragment's table Transformačné koeficienty; a heat pump maker's SCOP may replace them.",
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
                        ui.label(t("Photovoltaics made on site and used in the building"));
                        ui.add(
                            egui::DragValue::new(&mut c.pv_kwh)
                                .range(0.0..=1000000.0)
                                .speed(5.0)
                                .suffix(" kWh/a"),
                        );
                        ui.end_row();
                    });
                ui.weak(t(
                    "Photovoltaics: only what the building uses month by month counts (vyhl. 364/2012, príloha 1, pozn. x)); electricity sent to the grid gives A0+, not A0.",
                ));
                ui.separator();
                let (_, ha) = table30_row(c.heating, c.heat_by, c.heat_factor);
                let (_, wa) = table30_row(c.water, c.water_by, c.water_factor);
                let ([he, we, ve], pv) = electricity(&c);
                egui::Grid::new("fragment.table30.out")
                    .num_columns(3)
                    .striped(true)
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        ui.strong(t("Row"));
                        ui.strong(t("Elektrická energia"));
                        ui.strong(t("Energetický nosič n (energia prostredia – TČ)"));
                        ui.end_row();
                        for (row, e, a) in [
                            ("Vykurovanie", he, ha),
                            ("Príprava teplej vody", we, wa),
                            ("Chladenie a vetranie", ve, 0.0),
                        ] {
                            ui.label(row);
                            ui.label(egui::RichText::new(num(e, 3)).strong());
                            ui.label(egui::RichText::new(num(a, 3)).strong());
                            ui.end_row();
                        }
                    });
                ui.weak(t("Every other column of these rows: 0."));
                if pv > 0.0 {
                    ui.weak(format!(
                        "{} {} kWh/(m²a)",
                        t("Photovoltaics taken off the electricity:"),
                        num(pv, 3)
                    ));
                }
                let qp = PRIMARY_ELECTRICITY * (he + we + ve);
                let line = format!(
                    "{} {} kWh/(m²a)",
                    t("Primary energy qp (electricity fp 2,2):"),
                    num(qp, 3)
                );
                if c.family_house {
                    let ok = qp <= 54.0;
                    ui.label(
                        egui::RichText::new(format!(
                            "{line} – {}",
                            t(if ok {
                                "class A0 (family houses ≤ 54)"
                            } else {
                                "over A0 (family houses ≤ 54)"
                            })
                        ))
                        .strong()
                        .color(if ok {
                            egui::Color32::from_rgb(40, 140, 60)
                        } else {
                            egui::Color32::from_rgb(190, 60, 40)
                        }),
                    );
                } else {
                    ui.label(egui::RichText::new(line).strong());
                }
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
            pv_kwh: 0.0,
            family_house: true,
        };
        let ([he, we, ve], pv) = electricity(&c);
        assert_eq!((he, we, ve, pv), (24.013, 3.948, 0.0, 0.0));
        let qp = PRIMARY_ELECTRICITY * (he + we + ve);
        assert!((qp - 61.51).abs() < 0.01, "{qp}");
        c.fan_w = 17.0;
        c.pv_kwh = 600.0;
        let ([he, we, ve], pv) = electricity(&c);
        // 17 W · 8760 h / 148,532 m² = 1,003; 600 / 148,532 = 4,040
        assert_eq!(ve, 1.003);
        assert_eq!(pv, 4.04);
        assert_eq!(he, 19.973);
        assert_eq!(we, 3.948);
        // all the photovoltaics, more than the rows take: no negative row
        c.pv_kwh = 10_000.0;
        let (rows, pv) = electricity(&c);
        assert_eq!(rows, [0.0, 0.0, 0.0]);
        assert!(pv < 10_000.0 / 148.532);
    }
}
