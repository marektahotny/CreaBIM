//! The water demand of dwellings by vyhláška MŽP SR č. 684/2006 Z. z.
//! (Príloha č. 1, part A; Príloha č. 2): the average daily demand Qp
//! from the people and their specific demand, the most daily
//! Qm = Qp · kd and the most hourly Qh = Qm · kh. TP BVS (07/2025, čl.
//! VI.4e) chooses the water meter by it: Qn(Q3) ≈ Qh.

use serde::{Deserialize, Serialize};

/// How a flat is equipped (Príloha č. 1, A.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flat {
    /// 1.1 Central heating, central hot water, a bath: 145 l per person a day.
    #[default]
    Central,
    /// 1.2 Hot water heated locally, a bath: 135.
    LocalHot,
    /// 1.3 Other flats on the public main, with a shower too: 100.
    Other,
}

impl Flat {
    pub const ALL: [Flat; 3] = [Flat::Central, Flat::LocalHot, Flat::Other];

    /// Specific demand, l per person a day.
    pub fn litres(self) -> f64 {
        match self {
            Flat::Central => 145.0,
            Flat::LocalHot => 135.0,
            Flat::Other => 100.0,
        }
    }

    /// Its name as English UI text (translated by `tr`).
    pub fn name(self) -> &'static str {
        match self {
            Flat::Central => "central heating and hot water, bath (145)",
            Flat::LocalHot => "hot water heated locally, bath (135)",
            Flat::Other => "other, shower (100)",
        }
    }
}

/// The commune's size, which sets kd (Príloha č. 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Commune {
    /// Up to 1 000 people: kd = 2.0.
    Upto1000,
    Upto5000,
    /// 5 001 to 20 000 people: kd = 1.4; the middle of the table, the
    /// default until the commune is chosen (George 2026-12-02).
    #[default]
    Upto20000,
    Upto100000,
    Over100000,
}

impl Commune {
    pub const ALL: [Commune; 5] = [
        Commune::Upto1000,
        Commune::Upto5000,
        Commune::Upto20000,
        Commune::Upto100000,
        Commune::Over100000,
    ];

    /// The coefficient of daily unevenness kd.
    pub fn kd(self) -> f64 {
        match self {
            Commune::Upto1000 => 2.0,
            Commune::Upto5000 => 1.6,
            Commune::Upto20000 => 1.4,
            Commune::Upto100000 => 1.3,
            Commune::Over100000 => 1.2,
        }
    }

    /// Its name as English UI text.
    pub fn name(self) -> &'static str {
        match self {
            Commune::Upto1000 => "commune up to 1 000 people",
            Commune::Upto5000 => "commune of 1 001 to 5 000 people",
            Commune::Upto20000 => "commune of 5 001 to 20 000 people",
            Commune::Upto100000 => "commune of 20 001 to 100 000 people",
            Commune::Over100000 => "commune over 100 000 people",
        }
    }
}

/// The dwellings behind one water meter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dwelling {
    pub persons: u32,
    pub flat: Flat,
    /// In a family house, or metered on its own: the specific demand may
    /// be lowered by 25 % (A.2).
    pub lower_25: bool,
    /// A family house with more than standard equipment, a pool: raised
    /// by 15 % (A.2).
    pub raise_15: bool,
}

impl Default for Dwelling {
    fn default() -> Self {
        Dwelling {
            persons: 4,
            flat: Flat::Central,
            lower_25: true,
            raise_15: false,
        }
    }
}

impl Dwelling {
    /// Specific demand with A.2's changes, l per person a day; both
    /// changes taken of the table's value.
    pub fn litres(&self) -> f64 {
        let q = self.flat.litres();
        let mut f = 1.0;
        if self.lower_25 {
            f -= 0.25;
        }
        if self.raise_15 {
            f += 0.15;
        }
        q * f
    }

    /// Qp, l a day.
    pub fn qp_day(&self) -> f64 {
        self.persons as f64 * self.litres()
    }
}

/// The demand of a whole: Qp, Qm and Qh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Demand {
    /// Average daily, m³ a day.
    pub qp_m3_day: f64,
    /// Most daily, m³ a day.
    pub qm_m3_day: f64,
    /// Most hourly, l/s and m³/h.
    pub qh_ls: f64,
    pub qh_m3_h: f64,
}

/// kh (Príloha č. 2): 1.8, or 2.1 in a housing estate.
pub fn kh(housing_estate: bool) -> f64 {
    if housing_estate {
        2.1
    } else {
        1.8
    }
}

/// The demand of `qp_day` litres a day on average.
pub fn demand(qp_day: f64, commune: Commune, housing_estate: bool) -> Demand {
    let qm = qp_day * commune.kd();
    let qh_day = qm * kh(housing_estate);
    Demand {
        qp_m3_day: qp_day / 1000.0,
        qm_m3_day: qm / 1000.0,
        qh_ls: qh_day / 86_400.0,
        qh_m3_h: qh_day / 1000.0 / 24.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_house_of_four() {
        // 4 × 145 × 0.75 = 435 l/d; kd 2.0 → 870; kh 1.8 → 1566 l/d
        let d = Dwelling::default();
        assert!((d.qp_day() - 435.0).abs() < 1e-9);
        assert_eq!(Commune::default().kd(), 1.4);
        let q = demand(d.qp_day(), Commune::Upto1000, false);
        assert!((q.qm_m3_day - 0.87).abs() < 1e-12);
        assert!((q.qh_m3_h - 1.566 / 24.0).abs() < 1e-12);
        assert!((q.qh_ls - 1566.0 / 86_400.0).abs() < 1e-12);
    }
}

// ---------------------------------------------------------------------
// The other parts of Príloha č. 1 (B.5 / Príloha č. 3, C, D), the values
// read from the norm tables where they are loaded, and the demand of
// all the consumers behind one meter.
// ---------------------------------------------------------------------

use creabim_core::fireparams::{self, ParamTable};

/// The decree's values (Príloha č. 1 A, C, D and Príloha č. 2), columns
/// `key`, `avg`, `max`, `text`; a row loaded replaces the value built in
/// (the decree's own, from Zbierka zákonov č. 684/2006, čiastka 261).
pub const TABLE: &str = "water_demand";
/// Príloha č. 3 (specific demand of civic and technical amenities),
/// columns `key`, `unit`, `avg`, `text`; nothing is built in.
pub const TABLE_P3: &str = "water_demand_p3";
pub const TABLES: [&str; 2] = [TABLE, TABLE_P3];

/// An animal kind of Príloha č. 1 C.1: key, name, average and most l per
/// head a day, and whether C.2 (no litter, liquid manure flushed: +50 to
/// 100 %) may apply to it (cattle, pigs, horses, sheep).
pub struct AnimalKind {
    pub key: &'static str,
    pub name: &'static str,
    pub avg: f64,
    pub max: f64,
    pub slurry: bool,
}

/// Príloha č. 1 C.1 (the row "z toho potreba pre mliečnicu" is a part of
/// the dairy cows' value, not a kind of its own, so it is left out).
pub const ANIMALS: [AnimalKind; 17] = [
    AnimalKind {
        key: "c_dojnice",
        name: "dairy cows incl. milk handling and flushing",
        avg: 60.0,
        max: 80.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_byky",
        name: "bulls",
        avg: 50.0,
        max: 70.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_telce",
        name: "calves",
        avg: 10.0,
        max: 15.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_dobytok_viazany",
        name: "cattle, tied housing",
        avg: 25.0,
        max: 35.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_dobytok_volny",
        name: "cattle, loose housing",
        avg: 20.0,
        max: 35.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_prasnice_prasiatka",
        name: "sows with piglets",
        avg: 20.0,
        max: 30.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_prasnice_kance",
        name: "sows with boars",
        avg: 15.0,
        max: 20.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_prasiatka",
        name: "piglets from weaning to 30 kg",
        avg: 6.0,
        max: 10.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_ostatne_prasata",
        name: "other pigs",
        avg: 10.0,
        max: 15.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_kone",
        name: "horses",
        avg: 40.0,
        max: 60.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_ovce",
        name: "adult sheep and rams incl. yearling rams",
        avg: 8.0,
        max: 10.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_jahnata",
        name: "lambs",
        avg: 4.0,
        max: 6.0,
        slurry: true,
    },
    AnimalKind {
        key: "c_sliepky",
        name: "hens, free range",
        avg: 0.35,
        max: 0.75,
        slurry: false,
    },
    AnimalKind {
        key: "c_husi_kacice",
        name: "geese, ducks, free range",
        avg: 1.2,
        max: 1.5,
        slurry: false,
    },
    AnimalKind {
        key: "c_perlicky_morky",
        name: "guinea fowl, turkeys, free range",
        avg: 0.8,
        max: 1.0,
        slurry: false,
    },
    AnimalKind {
        key: "c_drobne",
        name: "other small animals",
        avg: 0.5,
        max: 0.8,
        slurry: false,
    },
    AnimalKind {
        key: "c_ine",
        name: "large-scale farm: by its technology (enter l/head a day)",
        avg: 0.0,
        max: 0.0,
        slurry: false,
    },
];

/// What employees wash after the shift (Príloha č. 1 D.4.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Work {
    /// 4.2.1 Hot and at once dirty operations: 220 l a person a shift.
    HotDirty,
    /// 4.2.2 Dirty and dusty, or hot and clean operations: 120.
    Dirty,
    /// 4.2.3 Clean operations only: 50.
    #[default]
    Clean,
    /// No washing or showering at work.
    None,
}

impl Work {
    pub const ALL: [Work; 4] = [Work::HotDirty, Work::Dirty, Work::Clean, Work::None];

    fn key(self) -> Option<&'static str> {
        match self {
            Work::HotDirty => Some("d_horuce_spinave"),
            Work::Dirty => Some("d_spinave"),
            Work::Clean => Some("d_ciste"),
            Work::None => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Work::HotDirty => "hot and dirty operations (D.4.2.1)",
            Work::Dirty => "dirty and dusty, or hot and clean operations (D.4.2.2)",
            Work::Clean => "clean operations only (D.4.2.3)",
            Work::None => "no washing at work",
        }
    }
}

/// The decree's values, those of the norm tables put over them.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    /// A.1.1 – A.1.3, l a person a day.
    pub flat: [f64; 3],
    /// A.2: the lowering and the raising, %.
    pub lower_pct: f64,
    pub raise_pct: f64,
    /// Príloha č. 2: kd by commune, as [`Commune::ALL`].
    pub kd: [f64; 5],
    pub kh: f64,
    pub kh_estate: f64,
    /// C.1 by [`ANIMALS`]: average and most, l a head a day.
    pub animals: Vec<(f64, f64)>,
    /// C.2: the raise for no litter, %, its least and most.
    pub slurry_pct: (f64, f64),
    /// D.4.1.1 drinking, D.4.1.2 works canteen, l a person a shift.
    pub drink: f64,
    pub canteen: f64,
    /// D.4.2 by [`Work::ALL`] (the last, none, is 0).
    pub wash: [f64; 4],
    /// D.2: share of the washing water drawn in the shift's last hour, %.
    pub last_hour_pct: f64,
    /// D.3: share of it to come in the shift's last half hour, %, and
    /// that time, minutes.
    pub wash_pct: f64,
    pub wash_min: f64,
    /// Príloha č. 3 rows loaded: key, unit, l a unit a day, text.
    pub amenities: Vec<(String, String, f64, String)>,
    /// Rows the norm tables gave (else the decree's built in).
    pub from_tables: usize,
}

impl Default for Values {
    fn default() -> Self {
        Values {
            flat: [145.0, 135.0, 100.0],
            lower_pct: 25.0,
            raise_pct: 15.0,
            kd: [2.0, 1.6, 1.4, 1.3, 1.2],
            kh: 1.8,
            kh_estate: 2.1,
            animals: ANIMALS.iter().map(|a| (a.avg, a.max)).collect(),
            slurry_pct: (50.0, 100.0),
            drink: 5.0,
            canteen: 25.0,
            wash: [220.0, 120.0, 50.0, 0.0],
            last_hour_pct: 50.0,
            wash_pct: 60.0,
            wash_min: 30.0,
            amenities: vec![],
            from_tables: 0,
        }
    }
}

const COMMUNE_KEYS: [&str; 5] = [
    "kd_1000",
    "kd_5000",
    "kd_20000",
    "kd_100000",
    "kd_nad_100000",
];

impl Values {
    /// The values with those of `tables` (all the tables loaded) over them.
    pub fn from_tables(tables: &[ParamTable]) -> Values {
        let mut v = Values::default();
        let find = |id: &str| tables.iter().find(|t| t.id == id && !t.rows.is_empty());
        if let Some(t) = find(TABLE) {
            let mut n = 0;
            let mut get = |key: &str, col: &str, into: &mut f64| {
                if let Some(x) = fireparams::number(t.cell(key, col)) {
                    *into = x;
                    n += 1;
                }
            };
            for (i, k) in ["a_1_1", "a_1_2", "a_1_3"].iter().enumerate() {
                get(k, "avg", &mut v.flat[i]);
            }
            get("a_2_znizenie", "avg", &mut v.lower_pct);
            get("a_2_zvysenie", "avg", &mut v.raise_pct);
            for (i, k) in COMMUNE_KEYS.iter().enumerate() {
                get(k, "avg", &mut v.kd[i]);
            }
            get("kh", "avg", &mut v.kh);
            get("kh_sidlisko", "avg", &mut v.kh_estate);
            for (i, a) in ANIMALS.iter().enumerate() {
                get(a.key, "avg", &mut v.animals[i].0);
                get(a.key, "max", &mut v.animals[i].1);
            }
            get("c_2_bez_podstielky", "avg", &mut v.slurry_pct.0);
            get("c_2_bez_podstielky", "max", &mut v.slurry_pct.1);
            get("d_pitie", "avg", &mut v.drink);
            get("d_kuchyna", "avg", &mut v.canteen);
            for (i, w) in Work::ALL.iter().enumerate() {
                if let Some(k) = w.key() {
                    get(k, "avg", &mut v.wash[i]);
                }
            }
            get("d_2_posledna_hodina", "avg", &mut v.last_hour_pct);
            get("d_3_umyvanie", "avg", &mut v.wash_pct);
            get("d_3_umyvanie_min", "avg", &mut v.wash_min);
            v.from_tables += n;
        }
        if let Some(t) = find(TABLE_P3) {
            for r in &t.rows {
                let key = r.first().cloned().unwrap_or_default();
                let cell = |c: &str| {
                    t.column(c)
                        .and_then(|i| r.get(i))
                        .cloned()
                        .unwrap_or_default()
                };
                if let Some(q) = fireparams::number(&cell("avg")) {
                    v.amenities.push((key, cell("unit"), q, cell("text")));
                }
            }
            v.from_tables += v.amenities.len();
        }
        v
    }

    pub fn kd(&self, c: Commune) -> f64 {
        let i = Commune::ALL.iter().position(|x| *x == c).unwrap_or(2);
        self.kd[i]
    }

    pub fn kh(&self, housing_estate: bool) -> f64 {
        if housing_estate {
            self.kh_estate
        } else {
            self.kh
        }
    }

    pub fn flat(&self, f: Flat) -> f64 {
        let i = Flat::ALL.iter().position(|x| *x == f).unwrap_or(0);
        self.flat[i]
    }

    /// A dwelling's specific demand with A.2's changes, l a person a day.
    pub fn dwelling_litres(&self, d: &Dwelling) -> f64 {
        let mut f = 1.0;
        if d.lower_25 {
            f -= self.lower_pct / 100.0;
        }
        if d.raise_15 {
            f += self.raise_pct / 100.0;
        }
        self.flat(d.flat) * f
    }

    /// D.4.2: l a person a shift for washing after work `w`.
    pub fn wash_of(&self, w: Work) -> f64 {
        self.wash(w)
    }

    fn wash(&self, w: Work) -> f64 {
        let i = Work::ALL.iter().position(|x| *x == w).unwrap_or(2);
        self.wash[i]
    }
}

/// Employees of one works (Príloha č. 1 D).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Employees {
    pub name: String,
    /// Employees in the strongest shift (D.1: only those working in the
    /// works itself).
    pub persons: u32,
    pub shifts: u32,
    pub canteen: bool,
    pub work: Work,
    /// The shift's length, h (D.2: the rest of the water spread over it).
    pub shift_hours: f64,
    /// Working days a year, for the annual demand.
    pub days: u32,
}

impl Default for Employees {
    fn default() -> Self {
        Employees {
            name: String::new(),
            persons: 10,
            shifts: 1,
            canteen: false,
            work: Work::Clean,
            shift_hours: 8.0,
            days: 250,
        }
    }
}

/// Animals of one kind (Príloha č. 1 C).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animals {
    /// The key of [`ANIMALS`].
    pub key: String,
    pub count: u32,
    /// C.2 raise, % (0, or 50 to 100 without litter with flushed manure).
    pub slurry_pct: f64,
    /// For "c_ine" (large-scale farm), l a head a day: average and most.
    pub own_avg: f64,
    pub own_max: f64,
}

impl Default for Animals {
    fn default() -> Self {
        Animals {
            key: ANIMALS[0].key.into(),
            count: 10,
            slurry_pct: 0.0,
            own_avg: 0.0,
            own_max: 0.0,
        }
    }
}

/// A civic or technical amenity (Príloha č. 1 B.5: by its actual demand,
/// else Príloha č. 3), or any other use by its actual demand (B.3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Amenity {
    /// The key of a row of Príloha č. 3 ([`TABLE_P3`]); empty: own value.
    pub key: String,
    pub text: String,
    pub unit: String,
    pub units: f64,
    /// l a unit a day (taken from Príloha č. 3 while `key` is set).
    pub litres: f64,
    /// Days of use a year, for the annual demand.
    pub days: u32,
}

impl Default for Amenity {
    fn default() -> Self {
        Amenity {
            key: String::new(),
            text: String::new(),
            unit: "osoba".into(),
            units: 10.0,
            litres: 0.0,
            days: 365,
        }
    }
}

/// The consumers behind a meter besides its dwellings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Consumers {
    pub amenities: Vec<Amenity>,
    pub employees: Vec<Employees>,
    pub animals: Vec<Animals>,
}

/// The demand of one consumer group, l.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    /// What it is (English UI text, then the detail).
    pub what: &'static str,
    pub detail: String,
    /// Average daily Qp, most daily Qm, l a day; most hourly Qh, l an
    /// hour; a year, m³.
    pub qp: f64,
    pub qm: f64,
    pub qh: f64,
    pub qr_m3: f64,
    /// D.3: the washing water's peak flow, l/s.
    pub wash_ls: f64,
    /// It goes to the sewer as waste water: not the animals' water (to
    /// the manure) nor the watering of Príloha č. 3 part III.
    pub to_sewer: bool,
}

/// The demand of everything behind one meter: its dwellings `d` and
/// consumers `c`.
pub fn parts(d: &Dwelling, c: &Consumers, commune: Commune, estate: bool, v: &Values) -> Vec<Part> {
    let kd = v.kd(commune);
    let kh = v.kh(estate);
    let mut out = vec![];
    // A, Príloha č. 2 bod 1 and 3
    if d.persons > 0 {
        let qp = d.persons as f64 * v.dwelling_litres(d);
        let qm = qp * kd;
        out.push(Part {
            what: "Dwellings (A)",
            detail: String::new(),
            qp,
            qm,
            qh: qm * kh / 24.0,
            qr_m3: qp * 365.0 / 1000.0,
            wash_ls: 0.0,
            to_sewer: true,
        });
    }
    // B.5, Príloha č. 3: counted like the residents' (bod 1, 3)
    for a in &c.amenities {
        let q = match v
            .amenities
            .iter()
            .find(|r| !a.key.is_empty() && r.0 == a.key)
        {
            Some(r) => r.2,
            None => a.litres,
        };
        let qp = a.units * q;
        let qm = qp * kd;
        out.push(Part {
            what: "Amenity (B, Príloha 3)",
            detail: a.text.clone(),
            qp,
            qm,
            qh: qm * kh / 24.0,
            qr_m3: qp * a.days as f64 / 1000.0,
            wash_ls: 0.0,
            to_sewer: !a.key.starts_with("p3_iii_"),
        });
    }
    // D: per shift; the day the same on all working days (D.2)
    for e in &c.employees {
        let n = e.persons as f64;
        let direct = n * (v.drink + if e.canteen { v.canteen } else { 0.0 });
        let wash = n * v.wash(e.work);
        let shift = direct + wash;
        let qp = shift * e.shifts.max(1) as f64;
        let last = wash * v.last_hour_pct / 100.0;
        let hours = e.shift_hours.max(1.0);
        out.push(Part {
            what: "Employees (D)",
            detail: e.name.clone(),
            qp,
            qm: qp,
            qh: last + (shift - last) / hours,
            qr_m3: qp * e.days as f64 / 1000.0,
            wash_ls: wash * v.wash_pct / 100.0 / (v.wash_min * 60.0),
            to_sewer: true,
        });
    }
    // C: design by the most values, not times kd (C.3); Qh by kh (Príloha č. 2 bod 5)
    for a in &c.animals {
        let Some(i) = ANIMALS.iter().position(|k| k.key == a.key) else {
            continue;
        };
        let (avg, max) = if ANIMALS[i].key == "c_ine" {
            (a.own_avg, a.own_max.max(a.own_avg))
        } else {
            v.animals[i]
        };
        let f = 1.0
            + if ANIMALS[i].slurry {
                a.slurry_pct / 100.0
            } else {
                0.0
            };
        let n = a.count as f64;
        let qp = n * avg * f;
        let qm = n * max * f;
        out.push(Part {
            what: "Animals (C)",
            detail: ANIMALS[i].name.to_string(),
            qp,
            qm,
            qh: qm * kh / 24.0,
            qr_m3: qp * 365.0 / 1000.0,
            wash_ls: 0.0,
            to_sewer: false,
        });
    }
    out
}

/// The domestic waste water of `parts`: the same as the water demand of
/// those that go to the sewer (Q24 = Qp, Qd = Qm, Qh). The decree has no
/// rule for it (§ 3 ods. 17: the inflow to a treatment plant is measured);
/// it is the common practice, George 2026-12-04.
pub fn sewage(parts: &[Part]) -> Part {
    let sewer: Vec<Part> = parts.iter().filter(|p| p.to_sewer).cloned().collect();
    let mut t = total(&sewer);
    t.what = "Waste water";
    t.wash_ls = 0.0;
    t
}

/// The parts summed: Qp, Qm (l a day), Qh (l an hour; the sum of the
/// groups' most hours, on the safe side of Príloha č. 2 bod 4), Qr (m³),
/// the washing peak (l/s).
pub fn total(parts: &[Part]) -> Part {
    let mut t = Part {
        what: "Total",
        ..Default::default()
    };
    for p in parts {
        t.qp += p.qp;
        t.qm += p.qm;
        t.qh += p.qh;
        t.qr_m3 += p.qr_m3;
        t.wash_ls += p.wash_ls;
    }
    t
}

#[cfg(test)]
mod more_tests {
    use super::*;

    #[test]
    fn the_built_in_values_are_the_old_ones() {
        let v = Values::default();
        for f in Flat::ALL {
            assert_eq!(v.flat(f), f.litres());
        }
        for c in Commune::ALL {
            assert_eq!(v.kd(c), c.kd());
        }
        let d = Dwelling::default();
        assert_eq!(v.dwelling_litres(&d), d.litres());
    }

    #[test]
    fn a_house_with_a_workshop_and_horses() {
        let v = Values::default();
        let d = Dwelling::default(); // 4 × 145 × 0,75 = 435 l/d
        let c = Consumers {
            employees: vec![Employees {
                persons: 10,
                shifts: 1,
                canteen: true,
                work: Work::Dirty,
                shift_hours: 8.0,
                days: 250,
                ..Default::default()
            }],
            animals: vec![Animals {
                key: "c_kone".into(),
                count: 2,
                ..Default::default()
            }],
            amenities: vec![],
        };
        let p = parts(&d, &c, Commune::Upto1000, false, &v);
        assert_eq!(p.len(), 3);
        // dwellings: Qm 870, Qh 870 × 1,8 / 24
        assert!((p[0].qm - 870.0).abs() < 1e-9);
        assert!((p[0].qh - 65.25).abs() < 1e-9);
        // employees: direct 10 × 30 = 300, washing 10 × 120 = 1200;
        // last hour 600 + (1500 − 600) / 8 = 712,5 l/h; D.3 720 l in 1800 s
        assert!((p[1].qp - 1500.0).abs() < 1e-9);
        assert!((p[1].qh - 712.5).abs() < 1e-9);
        assert!((p[1].wash_ls - 0.4).abs() < 1e-12);
        assert!((p[1].qr_m3 - 375.0).abs() < 1e-9);
        // horses: avg 40, most 60, not times kd
        assert!((p[2].qp - 80.0).abs() < 1e-9);
        assert!((p[2].qm - 120.0).abs() < 1e-9);
        let t = total(&p);
        assert!((t.qp - (435.0 + 1500.0 + 80.0)).abs() < 1e-9);
        // the horses' water does not go to the sewer
        let w = sewage(&p);
        assert!((w.qp - (435.0 + 1500.0)).abs() < 1e-9);
        assert!((w.qh - (p[0].qh + p[1].qh)).abs() < 1e-9);
    }

    #[test]
    fn a_table_row_replaces_the_built_in_value() {
        let t = fireparams::parse(
            "#table water_demand\n#columns key\tavg\tmax\ttext\na_1_1\t150\t\tx\nc_kone\t41\t61\tKone\n#table water_demand_p3\n#columns key\tunit\tavg\ttext\nskola\tžiak\t25\tŠkola\n",
        );
        let v = Values::from_tables(&t);
        assert_eq!(v.flat[0], 150.0);
        let i = ANIMALS.iter().position(|a| a.key == "c_kone").unwrap();
        assert_eq!(v.animals[i], (41.0, 61.0));
        assert_eq!(v.amenities.len(), 1);
        let c = Consumers {
            amenities: vec![Amenity {
                key: "skola".into(),
                units: 100.0,
                ..Default::default()
            }],
            ..Default::default()
        };
        let d = Dwelling {
            persons: 0,
            ..Default::default()
        };
        let p = parts(&d, &c, Commune::Upto20000, false, &v);
        assert!((p[0].qp - 2500.0).abs() < 1e-9);
        assert!((p[0].qm - 3500.0).abs() < 1e-9);
    }
}

/// The values for model `model`: the decree's, with the norm tables the
/// project or the application has loaded over them.
pub fn values_of(model: &creabim_core::Model) -> Values {
    let own = model
        .project_info()
        .map(|(_, p)| p.fire_params.clone())
        .unwrap_or_default();
    Values::from_tables(&fireparams::effective(&own))
}
