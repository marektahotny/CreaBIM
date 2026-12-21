//! A steel column's base plate with its anchor bolts (pätná doska a
//! kotvy, George 2026-12-21): what STN EN 1993-1-8 (6.2.2, 6.2.5,
//! 6.2.6.9–12, 6.2.8, 6.3.4, 5.2.2.5) needs to decide how stiff and how
//! strong the column's foot is. The values of the norm are in the
//! project's tables; here is only what the designer draws.

use serde::{Deserialize, Serialize};

/// Where the anchor bolts are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnchorLayout {
    /// Two rows of two bolts, one row past each flange (along the
    /// section's height h): what holds a moment.
    #[default]
    Outside,
    /// Two bolts on the column's axis across the web: a hinge.
    Axis,
}

impl AnchorLayout {
    pub const ALL: [AnchorLayout; 2] = [AnchorLayout::Outside, AnchorLayout::Axis];
    pub fn label(self) -> &'static str {
        match self {
            AnchorLayout::Outside => "4 anchors outside the flanges",
            AnchorLayout::Axis => "2 anchors on the column's axis",
        }
    }
    pub fn count(self) -> u32 {
        match self {
            AnchorLayout::Outside => 4,
            AnchorLayout::Axis => 2,
        }
    }
}

/// How an anchor bolt is held in the concrete (6.2.6.12(4), fig. 6.14).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnchorEnd {
    /// A washer plate (kotevná podložka) under the nut at its foot: no
    /// bond taken (6.2.6.12(6)).
    #[default]
    WasherPlate,
    /// A hook: only for fyb ≤ 300 MPa (6.2.6.12(5)).
    Hook,
}

impl AnchorEnd {
    pub const ALL: [AnchorEnd; 2] = [AnchorEnd::WasherPlate, AnchorEnd::Hook];
    pub fn label(self) -> &'static str {
        match self {
            AnchorEnd::WasherPlate => "Washer plate",
            AnchorEnd::Hook => "Hook",
        }
    }
}

/// The base plate under a steel column's foot. Lengths in mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BasePlate {
    /// Along the section's height h (the strong axis' plane) and across
    /// it (along the flanges' width b).
    pub l: f64,
    pub b: f64,
    pub t: f64,
    /// The plate's steel grade.
    pub grade: String,
    pub layout: AnchorLayout,
    /// "M16"; class "4.6", "5.6", "8.8".
    pub size: String,
    pub class: String,
    /// The bolts' axes from the plate's ends (along l) and its sides
    /// (along b).
    pub ex: f64,
    pub e: f64,
    pub end: AnchorEnd,
    /// Holes larger than normal: the bolts take no shear (6.2.2(5)).
    pub oversized: bool,
    /// The throat of the fillet weld of the column to the plate.
    pub weld_a: f64,
    /// The grout (podliatie) under the plate; its strength at least 0,2
    /// of the foundation's (6.2.5(7)).
    pub grout: f64,
    /// The foundation's concrete and its size round the plate (plan
    /// l × b along the plate's, depth under it); 0: as the plate (no
    /// spreading).
    pub concrete: String,
    pub found_l: f64,
    pub found_b: f64,
    pub found_h: f64,
    /// The plate cast into a concrete floor slab this thick over the
    /// footing (George 2026-12-21: anchored to the strip footing and
    /// encased by a 150 mm slab); 0: not cast in. Not covered by STN EN
    /// 1993-1-8 – waits for his norm pages.
    pub encased: f64,
}

impl Default for BasePlate {
    fn default() -> Self {
        Self {
            l: 300.0,
            b: 200.0,
            t: 15.0,
            grade: "S235".into(),
            layout: AnchorLayout::Outside,
            size: "M16".into(),
            class: "4.6".into(),
            ex: 40.0,
            e: 40.0,
            end: AnchorEnd::WasherPlate,
            oversized: false,
            weld_a: 5.0,
            grout: 30.0,
            concrete: "C20/25".into(),
            found_l: 0.0,
            found_b: 0.0,
            found_h: 0.0,
            encased: 0.0,
        }
    }
}

impl BasePlate {
    /// A plate fitted to a column h × b (mm): 50 mm past the section on
    /// the bolts' side for each row of bolts and 30 mm round it across.
    pub fn for_section(h: f64, b: f64) -> Self {
        let round = |v: f64| (v / 10.0).ceil() * 10.0;
        Self {
            l: round(h + 2.0 * 80.0),
            b: round(b + 2.0 * 30.0).max(120.0),
            ..Self::default()
        }
    }

    /// The bolts' places on the plate, mm, from its centre: x along l,
    /// y along b.
    pub fn bolts(&self) -> Vec<(f64, f64)> {
        let (x, y) = (self.l / 2.0 - self.ex, self.b / 2.0 - self.e);
        match self.layout {
            AnchorLayout::Outside => vec![(-x, -y), (-x, y), (x, -y), (x, y)],
            AnchorLayout::Axis => vec![(0.0, -y), (0.0, y)],
        }
    }

    /// "P 300 × 200 × 15, 4× M16 4.6".
    pub fn describe(&self) -> String {
        let n = |v: f64| format!("{v:.0}");
        format!(
            "P {} × {} × {} {}, {}× {} {}",
            n(self.l),
            n(self.b),
            n(self.t),
            self.grade,
            self.layout.count(),
            self.size,
            self.class
        )
    }
}
