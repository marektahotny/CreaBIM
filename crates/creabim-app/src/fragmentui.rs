//! Table 30 of ISOVER Fragment's Projektové hodnotenie ("Potreba
//! primárnej energie budovy"): Fragment works out the energy need of the
//! heating and the hot water itself (from the municipality, by its
//! monthly method), so this window takes those two numbers as Fragment
//! shows them and says what goes into which column for the heat source
//! of the model, by Fragment's own factors
//! ([`creabim_geom::fragment::Generator`]).

use super::CreaBimApp;
use creabim_geom::fragment::{
    generators, rating, table30_row, Generator, VentRating, PRIMARY_ELECTRICITY,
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
    /// building, kWh/a (vyhl. 364/2012 Z. z., príloha 1, pozn. x)).
    pub pv_kwh: f64,
    /// Fragment's building kind (druh budovy, [`creabim_geom::fragment::building_kind`]):
    /// 0 family house, 1 block of flats, 2 offices ….
    pub kind: i64,
}

impl Table30 {
    /// Whether forced ventilation and cooling count: vyhl. 364/2012 Z. z.
    /// v znení 35/2020 Z. z., príloha 3, table C "Nútené vetranie a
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
    let (he, _) = table30_row(c.heating, c.heat_by, c.heat_factor);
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
            cooling: 0.0,
            cooling_factor: 3.0,
            cooled_80: true,
            lighting: 0.0,
            pv_kwh: 0.0,
            kind: creabim_geom::fragment::building_kind(&use_),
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
                ui.weak(t(
                    "Photovoltaics: only what the building uses month by month counts (vyhl. 364/2012, príloha 1, pozn. x)); electricity sent to the grid gives A0+, not A0.",
                ));
                ui.separator();
                let (_, ha) = table30_row(c.heating, c.heat_by, c.heat_factor);
                let (_, wa) = table30_row(c.water, c.water_by, c.water_factor);
                let ([he, we, ve, le], pv) = electricity(&c);
                let kind = rating(c.kind);
                ui.label(format!("{} {}", t("Building kind:"), kind.name));
                egui::Grid::new("fragment.table30.out")
                    .num_columns(3)
                    .striped(true)
                    .spacing([18.0, 6.0])
                    .show(ui, |ui| {
                        ui.strong(t("Row"));
                        ui.strong(t("Elektrická energia"));
                        ui.strong(t("Energetický nosič n (energia prostredia – TČ)"));
                        ui.end_row();
                        for (row, e, a, rated) in [
                            ("Vykurovanie", he, ha, true),
                            ("Príprava teplej vody", we, wa, true),
                            ("Chladenie a vetranie", ve, 0.0, c.ventilation_rated()),
                            ("Osvetlenie", le, 0.0, c.lighting_rated()),
                        ] {
                            ui.label(row);
                            if rated {
                                ui.label(egui::RichText::new(num(e, 3)).strong());
                                ui.label(egui::RichText::new(num(a, 3)).strong());
                            } else {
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
                            "Family houses and blocks of flats: forced ventilation, cooling and lighting are not rated (vyhl. 364/2012 Z. z. as amended by 35/2020 Z. z., annex 3, tables C and D: nehodnotí sa). Leave rows Chladenie a vetranie and Osvetlenie at 0 in every column; heat recovery counts only through the heating need (ventilation inputs of the export).",
                        ));
                    }
                    VentRating::Rated if !c.cooled_80 => {
                        ui.weak(t(
                            "Cooled and forced-ventilated rooms under 80 % of the floor area: cooling and ventilation are not rated (vyhl. 364/2012, annex 3, note b)).",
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
                let qp = PRIMARY_ELECTRICITY * (he + we + ve + le);
                let line = format!(
                    "{} {} kWh/(m²a)",
                    t("Primary energy qp (electricity fp 2,2):"),
                    num(qp, 3)
                );
                let (class, color) = if qp <= kind.a0 {
                    ("class A0", egui::Color32::from_rgb(40, 140, 60))
                } else if qp <= kind.a1 {
                    ("class A1 (over A0)", egui::Color32::from_rgb(190, 60, 40))
                } else {
                    ("over A1", egui::Color32::from_rgb(190, 60, 40))
                };
                ui.label(
                    egui::RichText::new(format!(
                        "{line} – {} ({} A0 ≤ {}, A1 ≤ {})",
                        t(class),
                        kind.name,
                        num(kind.a0, 0),
                        num(kind.a1, 0)
                    ))
                    .strong()
                    .color(color),
                );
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
        };
        let ([he, we, ve, _], pv) = electricity(&c);
        assert_eq!((he, we, ve, pv), (24.013, 3.948, 0.0, 0.0));
        let qp = PRIMARY_ELECTRICITY * (he + we + ve);
        assert!((qp - 61.51).abs() < 0.01, "{qp}");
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
    /// 364/2012 Z. z. v znení 35/2020 Z. z., príloha 3) → row 0, qp only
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
        };
        assert!(!c.ventilation_rated() && !c.lighting_rated());
        let ([he, we, ve, le], _) = electricity(&c);
        assert_eq!((ve, le), (0.0, 0.0));
        let qp = PRIMARY_ELECTRICITY * (he + we + ve + le);
        assert!((qp - 61.51).abs() < 0.01, "{qp}");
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
}
