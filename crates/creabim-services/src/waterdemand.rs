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
