//! The enclosure of a distribution board sized to the gear its circuits
//! need (George 2026-12-17: "skriňa rozvádzača"): the main switch, a
//! breaker for each circuit, a breaker with residual current protection
//! where the circuit has a 30 mA RCD, a four-pole RCD in front of a
//! three-phase circuit's breaker. Their widths in modules and the
//! enclosures' sizes are the reference maker's (Hager, George's choice
//! 2026-12-17): the Volta brochure (Brozura_volta.pdf, table of sizes)
//! and the product pages on hager.com/cz (Počet modulů, Výška, Šířka,
//! Hloubka); copies in the project files, creabim/eli-rozvadzac/. Names
//! stay generic (public procurement); the maker's code only as the
//! reference product.

use crate::electrical::{self as el, DeviceKind};
use crate::objects;
use crate::{Element, ElementId, Model};

/// How the enclosure is set in the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mounting {
    /// Flush, in a niche of a masonry or concrete wall.
    #[default]
    Flush,
    /// Flush, in a hollow (plasterboard) partition.
    Hollow,
    /// On the wall's face.
    Surface,
}

impl Mounting {
    pub const ALL: [Mounting; 3] = [Mounting::Flush, Mounting::Hollow, Mounting::Surface];

    pub fn label(self) -> &'static str {
        match self {
            Mounting::Flush => "Flush in a solid wall",
            Mounting::Hollow => "Flush in a hollow partition",
            Mounting::Surface => "Surface mounted",
        }
    }
}

/// An enclosure of the reference range, its sizes in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enclosure {
    /// The reference product's code (Hager Volta).
    pub code: &'static str,
    pub mounting: Mounting,
    pub rows: u32,
    /// Modules on its rails, 12 a row.
    pub modules: u32,
    /// Its front: the cover frame's height and width, or the box's.
    pub height: f64,
    pub width: f64,
    /// How far it stands out of the wall's face.
    pub proud: f64,
    /// The niche for a flush one, height × width × depth.
    pub niche: Option<(f64, f64, f64)>,
}

/// The flush frame stands 4,5 mm proud: VU36NE is 94,5 mm deep in all
/// for a niche 90 mm deep (hager.com/cz); the frame is one for every size
/// and for the hollow-wall boxes (the brochure's table of frames).
const FRAME: f64 = 0.0045;

const fn flush(code: &'static str, rows: u32, h: f64, niche_h: f64) -> Enclosure {
    Enclosure {
        code,
        mounting: Mounting::Flush,
        rows,
        modules: rows * 12,
        height: h,
        width: 0.348,
        proud: FRAME,
        niche: Some((niche_h, 0.335, 0.090)),
    }
}

const fn hollow(code: &'static str, rows: u32, h: f64, niche_h: f64) -> Enclosure {
    Enclosure {
        code,
        mounting: Mounting::Hollow,
        rows,
        modules: rows * 12,
        height: h,
        width: 0.348,
        proud: FRAME,
        niche: Some((niche_h, 0.3145, 0.087)),
    }
}

const fn surface(code: &'static str, rows: u32, h: f64) -> Enclosure {
    Enclosure {
        code,
        mounting: Mounting::Surface,
        rows,
        modules: rows * 12,
        height: h,
        width: 0.305,
        proud: 0.0965,
        niche: None,
    }
}

/// Hager Volta, IP30, protection class II (Brozura_volta.pdf: flush VU..NE
/// frame 356,5/505,5/630,5/755,5/880,5 × 348, niches 340/490/615/740/865 ×
/// 335 × 90; hollow VH..NE niches 321/470/595/720/845 × 314,5 × 87;
/// surface VA..CN 245/370/515/640 × 305 × 96,5).
pub const ENCLOSURES: [Enclosure; 14] = [
    flush("VU12NE", 1, 0.3565, 0.340),
    flush("VU24NE", 2, 0.5055, 0.490),
    flush("VU36NE", 3, 0.6305, 0.615),
    flush("VU48NE", 4, 0.7555, 0.740),
    flush("VU60NE", 5, 0.8805, 0.865),
    hollow("VH12NE", 1, 0.3565, 0.321),
    hollow("VH24NE", 2, 0.5055, 0.470),
    hollow("VH36NE", 3, 0.6305, 0.595),
    hollow("VH48NE", 4, 0.7555, 0.720),
    hollow("VH60NE", 5, 0.8805, 0.845),
    surface("VA12CN", 1, 0.245),
    surface("VA24CN", 2, 0.370),
    surface("VA36CN", 3, 0.515),
    surface("VA48CN", 4, 0.640),
];

/// The gear on a board's rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    /// The main switch, two-pole on a single-phase feed, three-pole on a
    /// three-phase one.
    MainSwitch { poles: u32 },
    /// A circuit breaker, one- or three-pole.
    Breaker { poles: u32 },
    /// A breaker with residual current protection, one pole and neutral.
    Rcbo,
    /// A four-pole residual current device, 40 A.
    Rcd4,
}

impl Gear {
    /// Its width on the rail, modules of 17,5 mm (hager.com/cz: SBN240 2,
    /// SBN340 3, MBN1.. 1, MBN316 3, ADA916D 2, CDA440D 4).
    pub fn modules(self) -> u32 {
        match self {
            Gear::MainSwitch { poles } | Gear::Breaker { poles } => poles,
            Gear::Rcbo => 2,
            Gear::Rcd4 => 4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Gear::MainSwitch { .. } => "Main switch",
            Gear::Breaker { .. } => "Circuit breaker",
            Gear::Rcbo => "Residual current circuit breaker",
            Gear::Rcd4 => "Residual current device",
        }
    }

    /// The reference product's code.
    pub fn reference(self) -> &'static str {
        match self {
            Gear::MainSwitch { poles: 2 } => "SBN240",
            Gear::MainSwitch { .. } => "SBN340",
            Gear::Breaker { poles: 1 } => "MBN1..",
            Gear::Breaker { .. } => "MBN3..",
            Gear::Rcbo => "ADA9..D",
            Gear::Rcd4 => "CDA440D",
        }
    }
}

/// One line of a board's gear: what, its rating as written, how many.
#[derive(Clone, Debug, PartialEq)]
pub struct GearLine {
    pub gear: Gear,
    pub rating: String,
    pub count: u32,
}

/// The gear of the circuits fed from `board` (None: the circuits without
/// a board), the main switch first.
pub fn gear(model: &Model, board: Option<ElementId>) -> Vec<GearLine> {
    let circuits: Vec<&el::Circuit> = el::circuits(model)
        .into_iter()
        .map(|(_, c)| c)
        .filter(|c| c.board == board)
        .collect();
    let mut out: Vec<GearLine> = vec![];
    let mut add = |gear: Gear, rating: String| match out
        .iter_mut()
        .find(|l| l.gear == gear && l.rating == rating)
    {
        Some(l) => l.count += 1,
        None => out.push(GearLine {
            gear,
            rating,
            count: 1,
        }),
    };
    if board.is_some() && !circuits.is_empty() {
        let three = circuits.iter().any(|c| c.three_phase);
        add(
            Gear::MainSwitch {
                poles: if three { 3 } else { 2 },
            },
            "40 A".into(),
        );
    }
    let num = |v: f64| {
        if v.fract().abs() < 1e-9 {
            format!("{v:.0}")
        } else {
            format!("{v}").replace('.', ",")
        }
    };
    for c in &circuits {
        let b = c
            .breaker_a
            .map_or("B –".to_string(), |a| format!("B{}", num(a)));
        match (c.three_phase, c.rcd_ma) {
            (false, Some(ma)) => add(Gear::Rcbo, format!("{b}/{} mA", num(ma))),
            (false, None) => add(Gear::Breaker { poles: 1 }, b),
            (true, rcd) => {
                if let Some(ma) = rcd {
                    add(Gear::Rcd4, format!("40 A/{} mA", num(ma)));
                }
                add(Gear::Breaker { poles: 3 }, b);
            }
        }
    }
    out
}

/// The modules the gear takes.
pub fn modules(gear: &[GearLine]) -> u32 {
    gear.iter().map(|l| l.gear.modules() * l.count).sum()
}

/// The smallest enclosure of `mounting` taking `modules`; None when even
/// the largest is too small.
pub fn propose(mounting: Mounting, modules: u32) -> Option<&'static Enclosure> {
    ENCLOSURES
        .iter()
        .filter(|e| e.mounting == mounting)
        .find(|e| e.modules >= modules)
}

/// The enclosure board `e` was given (its own shape's part "Enclosure
/// <code>"), if any.
pub fn fitted(model: &Model, e: &Element) -> Option<&'static Enclosure> {
    let t = objects::type_of(model, e)?;
    t.parts.iter().find_map(|p| {
        let code = p.name.strip_prefix("Enclosure ")?;
        ENCLOSURES.iter().find(|x| x.code == code)
    })
}

/// Is `e` a distribution board in the building (not the meter pillar at
/// the plot's edge, which comes whole from the network's operator)?
pub fn is_board(model: &Model, e: &Element) -> bool {
    el::device_kind(model, e) == Some(DeviceKind::Board)
        && !objects::base_type_of(model, e)
            .and_then(|t| t.catalogue.as_deref())
            .is_some_and(|k| k.contains("pillar"))
}

/// A board's gear, the modules it takes, the enclosure it has and the
/// one proposed for its mounting.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub gear: Vec<GearLine>,
    pub modules: u32,
    pub fitted: Option<&'static Enclosure>,
    pub mounting: Mounting,
    pub proposed: Option<&'static Enclosure>,
}

impl Fit {
    /// The fitted enclosure is too small for the gear.
    pub fn too_small(&self) -> bool {
        self.fitted.is_some_and(|f| f.modules < self.modules)
    }
}

/// The fit of board `e`.
pub fn fit(model: &Model, e: &Element) -> Fit {
    let gear = gear(model, Some(e.id));
    let modules = modules(&gear);
    let fitted = fitted(model, e);
    let mounting = fitted.map_or_else(Mounting::default, |f| f.mounting);
    Fit {
        proposed: propose(mounting, modules),
        gear,
        modules,
        fitted,
        mounting,
    }
}

/// Board `e` given enclosure `x`: its own shape the enclosure's, its
/// type's height, supply and the materials of the parts named alike kept.
/// None when `e` is no placed object.
pub fn with_enclosure(model: &Model, e: &Element, x: &Enclosure) -> Option<objects::Object> {
    let crate::ElementKind::Object(o) = &e.kind else {
        return None;
    };
    let base = objects::base_type_of(model, e)?;
    let mut t = crate::catalogue::services::board_enclosure(x);
    t.offset = base.offset;
    t.supply = base.supply;
    t.catalogue = base.catalogue.clone();
    for p in &mut t.parts {
        let same = |b: &&objects::ObjectPart| {
            b.name == p.name || (b.name == "Enclosure" && p.name.starts_with("Enclosure "))
        };
        p.material = base.parts.iter().find(same).and_then(|b| b.material);
    }
    let mut o = o.clone();
    o.own = Some(Box::new(t));
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smallest_enclosure_that_takes_the_gear_is_proposed() {
        assert_eq!(propose(Mounting::Flush, 12).unwrap().code, "VU12NE");
        assert_eq!(propose(Mounting::Flush, 13).unwrap().code, "VU24NE");
        assert_eq!(propose(Mounting::Surface, 40).unwrap().code, "VA48CN");
        assert_eq!(propose(Mounting::Hollow, 60).unwrap().code, "VH60NE");
        assert!(propose(Mounting::Surface, 49).is_none());
    }

    #[test]
    fn a_board_given_an_enclosure_is_its_size_and_reads_back() {
        let mut m = crate::starter::starter_house();
        let board = m
            .iter()
            .find(|e| is_board(&m, e))
            .expect("the starter house has a board")
            .clone();
        let x = propose(Mounting::Flush, 30).unwrap();
        assert_eq!(x.code, "VU36NE");
        let o = with_enclosure(&m, &board, x).unwrap();
        let mut e = board.clone();
        e.kind = crate::ElementKind::Object(o);
        crate::Transaction::new("enclosure")
            .replace(board.clone(), e)
            .apply(&mut m)
            .unwrap();
        let e = m.get(board.id).unwrap();
        assert_eq!(fitted(&m, e).map(|f| f.code), Some("VU36NE"));
        let s = objects::type_of(&m, e).unwrap().size();
        assert!((s.x - 0.348).abs() < 1e-6, "{s}");
        assert!((s.z - 0.6305).abs() < 1e-6, "{s}");
        assert!((s.y - 0.0965).abs() < 1e-6, "{s}"); // 90 in the wall + 4,5 frame + 2 door
        assert_eq!(fit(&m, e).mounting, Mounting::Flush);
    }

    #[test]
    fn gear_takes_its_makers_widths() {
        let g = [
            GearLine {
                gear: Gear::MainSwitch { poles: 3 },
                rating: "40 A".into(),
                count: 1,
            },
            GearLine {
                gear: Gear::Rcbo,
                rating: "B16/30 mA".into(),
                count: 5,
            },
            GearLine {
                gear: Gear::Breaker { poles: 1 },
                rating: "B10".into(),
                count: 3,
            },
            GearLine {
                gear: Gear::Rcd4,
                rating: "40 A/30 mA".into(),
                count: 1,
            },
            GearLine {
                gear: Gear::Breaker { poles: 3 },
                rating: "B16".into(),
                count: 1,
            },
        ];
        assert_eq!(modules(&g), 3 + 10 + 3 + 4 + 3);
    }
}
