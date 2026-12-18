//! Hard landscape build-ups as a maker lays them: the paving, its bed and
//! the gravel courses under it, each layer with its own thickness, for the
//! take-off to list (George 2026-12-03: "spravit realnu skladbu... premac
//! ma nejake skladby").
//!
//! Source: PREMAC, "Zloženie podkladových vrstiev" (premac.sk, the PDF
//! linked from Dobre vedieť → Pracovné postupy → Pokládka betónovej
//! dlažby). Each build-up's diagram gives a range for the paving, the bed
//! and some courses; a layer starts at the value noted beside it and is
//! changed in Properties within that range.

use crate::{ElementId, ElementKind, Model};
use serde::{Deserialize, Serialize};

/// One layer of an area, from its top down.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AreaLayer {
    /// What it is: "Concrete paving", "Bedding: crushed stone 4/8 mm"…
    pub name: String,
    /// Metres.
    pub thickness: f64,
    /// The library material a section fills it with; none takes the one
    /// [`base_material`] names for it (George 2026-12-04: "jednotlive
    /// vrstvy by mali mat svoju vypln podla typu materialu").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
}

/// The Slovak base's material a PREMAC layer is made of, by its name:
/// the paving blocks are concrete ("Prostý betón"), the bed and every
/// course crushed stone ("Štrk, kamenivo").
pub fn base_material(layer: &str) -> Option<&'static str> {
    let n = layer.to_lowercase();
    // asphalt and the cement-bound mixture: no base material of their own
    if n.contains("asphalt") || n.contains("cbgm") || n.contains("coat") {
        None
    } else if n.contains("paving") || n.contains("concrete c") {
        Some("Prostý betón")
    } else if n.contains("crushed") || n.contains("bedding") {
        Some("Štrk, kamenivo (zhutnený násyp)")
    } else {
        None
    }
}

/// The material a layer is filled with in a section: its own, else the
/// project's material of the name [`base_material`] gives.
pub fn layer_material(model: &Model, layer: &AreaLayer) -> Option<ElementId> {
    if let Some(m) = layer.material.filter(|m| {
        matches!(
            model.get(*m).map(|e| &e.kind),
            Some(ElementKind::Material(_))
        )
    }) {
        return Some(m);
    }
    let name = base_material(&layer.name)?;
    model
        .iter()
        .find(|e| matches!(e.kind, ElementKind::Material(_)) && e.name == name)
        .map(|e| e.id)
}

/// A layer of a maker's build-up: its name, its starting thickness and the
/// range the maker gives, m.
pub struct BuildupLayer {
    pub name: &'static str,
    pub thickness: f64,
    pub range: (f64, f64),
}

/// A maker's (or a technical regulation's) build-up for a kind of
/// traffic.
pub struct Buildup {
    pub name: &'static str,
    pub layers: &'static [BuildupLayer],
    /// Where it comes from.
    pub source: &'static str,
    /// What it lies on, listed by the area.
    pub subgrade: &'static str,
    /// Whether it is laid of paving, its joints filled.
    pub joints: bool,
}

pub const SOURCE: &str = "PREMAC – Zloženie podkladových vrstiev";
/// What fills the joints (sand 0/2 mm in every PREMAC build-up), listed
/// by the paved area.
pub const JOINTS: &str = "Joint fill: sand 0/2 mm";
/// What every build-up lies on: the natural ground compacted, listed by
/// the area.
pub const SUBGRADE: &str = "Subgrade: natural soil, compacted";

const fn l(name: &'static str, thickness: f64, lo: f64, hi: f64) -> BuildupLayer {
    BuildupLayer {
        name,
        thickness,
        range: (lo, hi),
    }
}

const PAVING: &str = "Concrete paving";
/// TP 01/2014's paving, 40 to 80 mm (its kind not given).
const TP_PAVING: &str = "Paving";
const AC8: &str = "Wearing course: asphalt concrete AC 8";
/// A tack coat between the asphalt and the bound base: no thickness.
const TACK: &str = "Tack coat SP 0,4–0,6 kg/m² residual bitumen";
const CBGM: &str = "Base: cement-bound granular mixture CBGM C5/6";
const GUARD_60: &str = "Protective course: crushed aggregate ŠD 31,5 GC, Epr,r > 60 MPa";
pub const TP_01_2014: &str = "TP 01/2014 (MDVRR SR), príloha 1";
/// What TP 01/2014's build-ups lie on.
pub const TP_SUBGRADE: &str = "Subgrade: bearing capacity Epr,r > 40 MPa";
const BED: &str = "Bedding: crushed stone 4/8 mm";

/// PREMAC's four build-ups, lightest first. The ranges are PREMAC's; the
/// starting value is the upper end for the paving and the courses, the
/// middle for the bed (3 to 5 cm, "Pokládka betónovej dlažby").
pub const BUILDUPS: [Buildup; 10] = [
    Buildup {
        name: "PREMAC – footpaths",
        source: SOURCE,
        subgrade: SUBGRADE,
        joints: true,
        layers: &[
            l(PAVING, 0.06, 0.04, 0.06),
            l(BED, 0.04, 0.03, 0.05),
            l("Base: crushed aggregate 0/16 mm", 0.20, 0.15, 0.20),
        ],
    },
    Buildup {
        name: "PREMAC – cycle paths and service roads",
        source: SOURCE,
        subgrade: SUBGRADE,
        joints: true,
        layers: &[
            l(PAVING, 0.08, 0.06, 0.08),
            l(BED, 0.04, 0.03, 0.05),
            l("Sub-base: crushed aggregate 0/16 mm", 0.15, 0.15, 0.15),
            l("Base: crushed aggregate 0/32 mm", 0.20, 0.20, 0.20),
        ],
    },
    Buildup {
        name: "PREMAC – areas and roads for vehicles up to 3,5 t",
        source: SOURCE,
        subgrade: SUBGRADE,
        joints: true,
        layers: &[
            l(PAVING, 0.08, 0.06, 0.08),
            l(BED, 0.04, 0.03, 0.05),
            l("Sub-base: crushed aggregate 0/16 mm", 0.20, 0.20, 0.20),
            l("Base: crushed aggregate 0/32 mm", 0.20, 0.20, 0.20),
        ],
    },
    Buildup {
        name: "PREMAC – areas and roads for vehicles over 3,5 t",
        source: SOURCE,
        subgrade: SUBGRADE,
        joints: true,
        layers: &[
            l(PAVING, 0.10, 0.10, 0.10),
            l(BED, 0.04, 0.03, 0.05),
            l("Sub-base: crushed aggregate 0/16 mm", 0.10, 0.10, 0.10),
            l("Sub-base: crushed aggregate 0/32 mm", 0.10, 0.10, 0.10),
            l("Base: crushed aggregate 0/63 mm", 0.20, 0.20, 0.20),
        ],
    },
    // TP 01/2014 (MDVRR SR, "Navrhovanie a realizácia dodatočných
    // jazdných pruhov, napojenia vozoviek a priečnych rozkopávok cestných
    // komunikácií"), príloha 1, listy 4 to 9 (George 2026-12-18: the
    // public build-ups by load). Each course "at least" the thickness
    // given; the bed's thickness the TP does not give: PREMAC's 3 to 5 cm.
    Buildup {
        name: "TP 01/2014 – D: asphalt AC 8, concrete base (TDZ V, VI)",
        source: TP_01_2014,
        subgrade: TP_SUBGRADE,
        joints: false,
        layers: &[
            l(AC8, 0.05, 0.05, 0.05),
            l(TACK, 0.0, 0.0, 0.0),
            l("Base: concrete C 12/15", 0.20, 0.20, 1.0),
            l(GUARD_60, 0.15, 0.15, 1.0),
        ],
    },
    Buildup {
        name: "TP 01/2014 – E: asphalt AC 8, CBGM base (TDZ V, VI)",
        source: TP_01_2014,
        subgrade: TP_SUBGRADE,
        joints: false,
        layers: &[
            l(AC8, 0.05, 0.05, 0.05),
            l(TACK, 0.0, 0.0, 0.0),
            l(CBGM, 0.15, 0.15, 1.0),
            l(GUARD_60, 0.15, 0.15, 1.0),
        ],
    },
    Buildup {
        name: "TP 01/2014 – F: mastic asphalt MA, concrete base (TDZ V, VI)",
        source: TP_01_2014,
        subgrade: TP_SUBGRADE,
        joints: false,
        layers: &[
            l("Wearing course: mastic asphalt MA D", 0.04, 0.04, 0.04),
            l(TACK, 0.0, 0.0, 0.0),
            l("Base: concrete C 12/15", 0.20, 0.20, 1.0),
            l(
                "Protective course: crushed aggregate ŠD 31,5 GC, Epr,r > 70 MPa",
                0.20,
                0.20,
                1.0,
            ),
        ],
    },
    Buildup {
        name: "TP 01/2014 – G: footpath paving, a lorry once in a while",
        source: TP_01_2014,
        subgrade: TP_SUBGRADE,
        joints: true,
        layers: &[
            l(TP_PAVING, 0.08, 0.04, 0.08),
            l(BED, 0.04, 0.03, 0.05),
            l(CBGM, 0.20, 0.20, 1.0),
            l(GUARD_60, 0.15, 0.15, 1.0),
        ],
    },
    Buildup {
        name: "TP 01/2014 – H: footpath paving, cars drive over it",
        source: TP_01_2014,
        subgrade: TP_SUBGRADE,
        joints: true,
        layers: &[
            l(TP_PAVING, 0.08, 0.04, 0.08),
            l(BED, 0.04, 0.03, 0.05),
            l(
                "Base: crushed aggregate ŠD 31,5 GC, Epr,r > 70 MPa",
                0.20,
                0.20,
                1.0,
            ),
            l(GUARD_60, 0.15, 0.15, 1.0),
        ],
    },
    Buildup {
        name: "TP 01/2014 – I: footpath paving, no vehicles",
        source: TP_01_2014,
        subgrade: TP_SUBGRADE,
        joints: true,
        layers: &[
            l(TP_PAVING, 0.08, 0.04, 0.08),
            l(BED, 0.04, 0.03, 0.05),
            l(
                "Base: crushed aggregate ŠD 31,5 GC, Epr,r > 60 MPa",
                0.15,
                0.15,
                1.0,
            ),
            l(
                "Protective course: crushed aggregate ŠD 31,5 GC, Epr,r > 50 MPa",
                0.15,
                0.15,
                1.0,
            ),
        ],
    },
];

/// The build-up named `name`.
pub fn buildup(name: &str) -> Option<&'static Buildup> {
    BUILDUPS.iter().find(|b| b.name == name)
}

impl Buildup {
    /// Its layers as an area keeps them.
    pub fn layers(&self) -> Vec<AreaLayer> {
        self.layers
            .iter()
            .map(|x| AreaLayer {
                name: x.name.into(),
                thickness: x.thickness,
                material: None,
            })
            .collect()
    }

    pub fn thickness(&self) -> f64 {
        self.layers.iter().map(|x| x.thickness).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_premac_layer_has_a_base_material() {
        let names = crate::skbase::base_material_names();
        for b in BUILDUPS.iter().filter(|b| b.source == SOURCE) {
            for x in b.layers {
                let m = base_material(x.name).expect(x.name);
                assert!(names.iter().any(|n| n == m), "{m}");
            }
        }
    }

    #[test]
    fn premacs_build_ups_are_as_its_sheet_gives_them() {
        // the car park's: 80 + 40 + 200 + 200 mm
        let b = buildup("PREMAC – areas and roads for vehicles up to 3,5 t").unwrap();
        assert!((b.thickness() - 0.52).abs() < 1e-9);
        for b in &BUILDUPS {
            for x in b.layers {
                assert!(
                    x.range.0 <= x.thickness && x.thickness <= x.range.1,
                    "{}",
                    x.name
                );
            }
        }
        // TP 01/2014 list 5 (E): 50 + 150 + 150 mm
        let e = BUILDUPS.iter().find(|b| b.name.contains("– E:")).unwrap();
        assert!((e.thickness() - 0.35).abs() < 1e-9);
        // its asphalt and CBGM have no base material, its crushed
        // aggregate has
        for x in e.layers {
            if x.name.contains("ŠD") {
                assert!(base_material(x.name).is_some());
            } else {
                assert!(base_material(x.name).is_none(), "{}", x.name);
            }
        }
    }
}
