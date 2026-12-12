//! The metal substructure of a suspended plasterboard ceiling (nosná
//! konštrukcia podhľadu: CD/UD profiles, hangers, connectors, screws),
//! as the maker's system gives it (George 2026-12-08: "Ako by sme do
//! skladby dostali aj závesy a konštrukciu?", maker NORGIPS chosen on
//! the decision card).
//!
//! Every value is the maker's, read 2026-12-08 from the system pages of
//! sk.norgips.eu (riešenia › Podhľady › Podhľady s jednovrstvovým plášťom
//! zo sadrokartónových dosiek na dvojúrovňovej podpernej konštrukcii):
//! the spacings and the weight from "Technické parametre" and "Prvky
//! podhľadu", the quantities per m² from the system's material calculator
//! (sk.norgips.eu/riesenia/<id>/json/), which the maker says leave out
//! waste and are indicative. The board itself is a layer of the build-up
//! and is not listed again.

use serde::{Deserialize, Serialize};

/// How the grid hangs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hanging {
    /// "S": otočné závesy s pružinou + upevňovacie tyče.
    Spring,
    /// "ES": závesy ES / ES Plus (priame), to concrete or timber.
    Direct,
    /// "N": otočné závesy s nóniom + závesy nónius.
    Nonius,
}

/// What an item is counted in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Metre,
    Piece,
    Kilogram,
}

impl Unit {
    pub fn label(self) -> &'static str {
        match self {
            Unit::Metre => "m",
            Unit::Piece => "ks",
            Unit::Kilogram => "kg",
        }
    }
}

/// One item of the system and how much of it a m² of ceiling takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub name: &'static str,
    pub per_m2: f64,
    pub unit: Unit,
}

/// A maker's ceiling system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct System {
    /// Kept in the build-up ([`crate::Assembly::grid`]).
    pub key: &'static str,
    /// "NORGIPS SP - 1x15 GKF DF/CD 60, ES".
    pub name: &'static str,
    pub hanging: Hanging,
    /// Hangers along a main profile at most, main (hlavná vrstva) CD 60
    /// and support (nosná vrstva) CD 60 axial spacings, m.
    pub hangers: f64,
    pub main: f64,
    pub support: f64,
    /// The whole ceiling's weight without insulation, kg/m², and its
    /// board's (the maker's board table), kg/m²: the substructure is the
    /// difference.
    pub weight: f64,
    pub board_weight: f64,
    /// Fire resistance and its classification.
    pub fire: &'static str,
    pub items: &'static [Item],
    /// The maker's system id (its page's calculator:
    /// sk.norgips.eu/riesenia/<id>/json/).
    pub id: &'static str,
}

impl System {
    /// The substructure's own weight (profiles, hangers, connectors,
    /// screws, joint compound), kg/m².
    pub fn substructure_weight(&self) -> f64 {
        self.weight - self.board_weight
    }

    /// Where its values come from.
    pub fn source(&self) -> String {
        format!(
            "{SRC}{} (sk.norgips.eu/riesenia/{}/json/, 2026-12-08)",
            self.name, self.id
        )
    }
}

const fn it(name: &'static str, per_m2: f64, unit: Unit) -> Item {
    Item { name, per_m2, unit }
}

/// Common to all six: profiles, connectors, screws, fixings of the UD,
/// joint compound and tape (Q1 + Q2).
macro_rules! items {
    ($($hang:expr),* $(,)?) => {
        &[
            it("Profil CD 60 z plechu s hrúbkou 0,6 mm", 3.80, Unit::Metre),
            it("Profil UD 30 z plechu s hrúbkou 0,6 mm", 0.80, Unit::Metre),
            it("Tesniaca páska NORGIPS šírky 30 mm", 0.80, Unit::Metre),
            it("Krížové spojky 60/60", 2.80, Unit::Piece),
            it("Pozdĺžne spojky NORGIPS (v prípade potreby)", 0.70, Unit::Piece),
            $($hang,)*
            it("Skrutky do plechu 3,5 x 25 mm", 25.0, Unit::Piece),
            it("Upevňovacie kolíky min. 6 x 40 mm (na upevnenie profilov UD 30)", 1.50, Unit::Piece),
            it("NORGIPS Start & Finish (Q1)", 0.20, Unit::Kilogram),
            it("Textilná páska 50 mm", 1.30, Unit::Metre),
            it("NORGIPS Start & Finish (Q2)", 0.10, Unit::Kilogram),
        ]
    };
}

const SPRING: &[Item] = items!(
    it("Otočné závesy s pružinou", 1.40, Unit::Piece),
    it("Upevňovacie tyče", 1.40, Unit::Piece),
    it(
        "Oceľové rozperky min. ∅ 6 x 40 mm (na upevnenie závesov)",
        1.40,
        Unit::Piece
    ),
);
const DIRECT: &[Item] = items!(
    it("Závesy NORGIPS ES 60/75", 1.30, Unit::Piece),
    it(
        "Samorezné skrutky do plechu typu „Blcha“ 3,5 x 9,5 mm",
        12.0,
        Unit::Piece
    ),
    it(
        "Oceľové rozperky min. ∅ 6 x 40 mm (na upevnenie závesov)",
        1.30,
        Unit::Piece
    ),
);
const NONIUS: &[Item] = items!(
    it("Otočné závesy s nóniom", 1.30, Unit::Piece),
    it("Závesy nónius", 1.30, Unit::Piece),
    it("Kolík na nónius", 2.60, Unit::Piece),
    it(
        "Samorezné skrutky do plechu typu „Blcha“ 3,5 x 9,5 mm",
        12.0,
        Unit::Piece
    ),
    it(
        "Oceľové rozperky min. ∅ 6 x 40 mm (na upevnenie závesov)",
        1.30,
        Unit::Piece
    ),
);

const SRC: &str = "sk.norgips.eu – Podhľady s jednovrstvovým plášťom na dvojúrovňovej \
                   podpernej konštrukcii, systém ";
const FIRE: &str = "EI 15 (klasifikácia č. 3/N/2016/CZ)";

/// The systems for one 15 mm layer of fire boards, the boards George's
/// ceilings use (NORGIPS S GKF DF 15 and GKFI DFH2 15; 14,0 kg/m² each
/// by the maker's board table).
pub const SYSTEMS: [System; 6] = [
    sys(
        "norgips-sp-1x15-gkf-df-cd60-s",
        "NORGIPS SP - 1x15 GKF DF/CD 60, S",
        Hanging::Spring,
        SPRING,
        "6322",
    ),
    sys(
        "norgips-sp-1x15-gkf-df-cd60-es",
        "NORGIPS SP - 1x15 GKF DF/CD 60, ES",
        Hanging::Direct,
        DIRECT,
        "6330",
    ),
    sys(
        "norgips-sp-1x15-gkf-df-cd60-n",
        "NORGIPS SP - 1x15 GKF DF/CD 60, N",
        Hanging::Nonius,
        NONIUS,
        "6337",
    ),
    sys(
        "norgips-sp-1x15-gkfi-dfh2-cd60-s",
        "NORGIPS SP - 1x15 GKFI DFH2/CD 60, S",
        Hanging::Spring,
        SPRING,
        "6323",
    ),
    sys(
        "norgips-sp-1x15-gkfi-dfh2-cd60-es",
        "NORGIPS SP - 1x15 GKFI DFH2/CD 60, ES",
        Hanging::Direct,
        DIRECT,
        "6331",
    ),
    sys(
        "norgips-sp-1x15-gkfi-dfh2-cd60-n",
        "NORGIPS SP - 1x15 GKFI DFH2/CD 60, N",
        Hanging::Nonius,
        NONIUS,
        "6338",
    ),
];

const fn sys(
    key: &'static str,
    name: &'static str,
    hanging: Hanging,
    items: &'static [Item],
    id: &'static str,
) -> System {
    System {
        key,
        name,
        hanging,
        hangers: 0.85,
        main: 1.00,
        support: 0.40,
        weight: 17.0,
        board_weight: 14.0,
        fire: FIRE,
        items,
        id,
    }
}

/// The system kept under `key`.
pub fn system(key: &str) -> Option<&'static System> {
    SYSTEMS.iter().find(|s| s.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 10 × 5 m ceiling of the ES system: the maker's quantities per
    /// m² times 50 m² in the take-off.
    #[test]
    fn the_takeoff_lists_the_grid_of_a_ceiling() {
        use crate::assembly::{Assembly, AssemblyUse, Layer, LayerFunction};
        use crate::{Ceiling, Element, ElementKind, Level, Model, Transaction};
        use glam::DVec2;
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let mut a = Assembly::new(
            AssemblyUse::Ceiling,
            vec![Layer::new(LayerFunction::Finish, None, 0.015)],
        );
        a.grid = Some("norgips-sp-1x15-gkf-df-cd60-es".into());
        let ae = Element::new("Podhľad", ElementKind::Assembly(a));
        let c = Ceiling {
            level: lv.id,
            boundary: vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(10.0, 0.0),
                DVec2::new(10.0, 5.0),
                DVec2::new(0.0, 5.0),
            ],
            room: None,
            height: 2.6,
            thickness: 0.015,
            material: None,
            grid: 0.0,
            assembly: Some(ae.id),
            roof_space: None,
        };
        let ce = Element::new("Podhľad", ElementKind::Ceiling(c));
        let mut m = Model::new();
        Transaction::new("t")
            .insert(lv)
            .insert(ae)
            .insert(ce)
            .apply(&mut m)
            .unwrap();
        let lines = crate::takeoff::grid_lines(&m);
        let sys = system("norgips-sp-1x15-gkf-df-cd60-es").unwrap();
        assert_eq!(lines.len(), sys.items.len());
        let find = |p: &str| {
            lines
                .iter()
                .find(|l| l.label.as_deref().unwrap().contains(p))
                .unwrap()
        };
        assert!((find("Profil CD 60").quantity.length - 190.0).abs() < 1e-9);
        assert!((find("Profil UD 30").quantity.length - 40.0).abs() < 1e-9);
        assert_eq!(find("Závesy NORGIPS ES").quantity.count, 65);
        assert_eq!(find("Krížové spojky").quantity.count, 140);
        assert_eq!(find("3,5 x 25").quantity.count, 1250);
        assert!(find("(Q1)")
            .label
            .as_deref()
            .unwrap()
            .starts_with("10,0 kg"));
        assert!(lines.iter().all(|l| l.category == "Ceilings"));
    }

    #[test]
    fn every_system_is_the_makers() {
        for s in &SYSTEMS {
            assert_eq!(system(s.key), Some(s));
            assert!((s.substructure_weight() - 3.0).abs() < 1e-12);
            // two CD layers at 1,0 and 0,4 m take 3,5 m/m²; the maker
            // counts 3,8 with the ends and laps
            assert!((1.0 / s.main + 1.0 / s.support - 3.5).abs() < 1e-12);
            assert!(s
                .items
                .iter()
                .any(|i| i.name.starts_with("Profil CD 60") && i.per_m2 == 3.8));
        }
    }
}
