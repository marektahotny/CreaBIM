//! The table of drawing kinds (George 2026-12-21, "tabuľka druhov
//! výkresov"): which categories each kind of drawing shows. Its defaults
//! are here, in one place instead of exceptions in the drawing code; what
//! an office changes is kept in its style pack, so it goes with the pack
//! to the next project. A view's own settings and its template win over it.

use crate::viewmodes::{Purpose, Trade};
use crate::visibility::Category;
use crate::{Model, View, ViewKind};
use serde::{Deserialize, Serialize};

/// A kind of drawing: a column of the table. How the view looks comes
/// first (a trade's roof plan is a roof plan), then whom a storey's plan
/// is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DrawingKind {
    /// The architect's floor plan.
    Plan,
    /// A blind plan, for a trade to draw into.
    Blind,
    Plumbing,
    Heating,
    Ventilation,
    MedGas,
    Electrical,
    /// All the trades' plan and the coordination.
    Coordination,
    Structural,
    FireSafety,
    Roof,
    RoofFraming,
    Site,
    Excavation,
    /// The plan of the site's own level, where the terrain is modelled.
    Terrain,
    /// Sections and elevations.
    Section,
    ThreeD,
    /// One of a newer CreaBIM.
    #[serde(other)]
    Other,
}

impl DrawingKind {
    pub const ALL: [DrawingKind; 17] = [
        DrawingKind::Plan,
        DrawingKind::Blind,
        DrawingKind::Plumbing,
        DrawingKind::Heating,
        DrawingKind::Ventilation,
        DrawingKind::MedGas,
        DrawingKind::Electrical,
        DrawingKind::Coordination,
        DrawingKind::Structural,
        DrawingKind::FireSafety,
        DrawingKind::Roof,
        DrawingKind::RoofFraming,
        DrawingKind::Site,
        DrawingKind::Excavation,
        DrawingKind::Terrain,
        DrawingKind::Section,
        DrawingKind::ThreeD,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DrawingKind::Plan => "Floor plan",
            DrawingKind::Blind => "Blind drawing",
            DrawingKind::Plumbing => Trade::Plumbing.label(),
            DrawingKind::Heating => Trade::Heating.label(),
            DrawingKind::Ventilation => Trade::Ventilation.label(),
            DrawingKind::MedGas => Trade::MedGas.label(),
            DrawingKind::Electrical => Trade::Electrical.label(),
            DrawingKind::Coordination => "Coordination",
            DrawingKind::Structural => "Structural (STA)",
            DrawingKind::FireSafety => "Fire safety (PBS)",
            DrawingKind::Roof => "Roof plan",
            DrawingKind::RoofFraming => "Roof framing drawing",
            DrawingKind::Site => "Site plan",
            DrawingKind::Excavation => "Excavation plan",
            DrawingKind::Terrain => "Terrain model",
            DrawingKind::Section => "Section and elevation",
            DrawingKind::ThreeD => "3D view",
            DrawingKind::Other => "Other",
        }
    }

    /// A column's heading.
    pub fn short(self) -> &'static str {
        match self {
            DrawingKind::Plan => "ASR",
            DrawingKind::Blind => "Blind",
            DrawingKind::Plumbing => "ZTI",
            DrawingKind::Heating => "VYK",
            DrawingKind::Ventilation => "VZT",
            DrawingKind::MedGas => "MED",
            DrawingKind::Electrical => "ELI",
            DrawingKind::Coordination => "KOO",
            DrawingKind::Structural => "STA",
            DrawingKind::FireSafety => "PBS",
            DrawingKind::Roof => "Roof",
            DrawingKind::RoofFraming => "Krov",
            DrawingKind::Site => "Site plan",
            DrawingKind::Excavation => "Excavation",
            DrawingKind::Terrain => "Terrain",
            DrawingKind::Section => "Section, elevation",
            DrawingKind::ThreeD => "3D",
            DrawingKind::Other => "Other",
        }
    }

    /// Are the trades' pipes and terminals never in it, as they belong to
    /// the trades' own drawings (see [`crate::viewmodes::belongs`])?
    pub fn leaves_to_trades(self, c: Category) -> bool {
        matches!(c, Category::Pipes | Category::Valves | Category::Terminals)
            && matches!(
                self,
                DrawingKind::Plan
                    | DrawingKind::Blind
                    | DrawingKind::Structural
                    | DrawingKind::FireSafety
                    | DrawingKind::RoofFraming
                    | DrawingKind::Excavation
                    | DrawingKind::Terrain
            )
    }

    /// The kind of drawing `v` is; none for a table.
    pub fn of(model: &Model, v: &View) -> Option<DrawingKind> {
        let level = match v.kind {
            ViewKind::Plan { level, .. } => level,
            ViewKind::Section { .. } => return Some(DrawingKind::Section),
            ViewKind::Axonometric { .. } => return Some(DrawingKind::ThreeD),
            ViewKind::Schedule { .. } => return None,
        };
        let r = &v.graphics.range;
        Some(if r.is_site() {
            DrawingKind::Site
        } else if r.excavation {
            DrawingKind::Excavation
        } else if r.roof_framing {
            DrawingKind::RoofFraming
        } else if r.from_above {
            DrawingKind::Roof
        } else if model.site_level() == Some(level) {
            DrawingKind::Terrain
        } else {
            match Purpose::of(v) {
                Purpose::Architecture => DrawingKind::Plan,
                Purpose::Blind => DrawingKind::Blind,
                Purpose::Trade(Trade::Plumbing) => DrawingKind::Plumbing,
                Purpose::Trade(Trade::Heating) => DrawingKind::Heating,
                Purpose::Trade(Trade::Ventilation) => DrawingKind::Ventilation,
                Purpose::Trade(Trade::MedGas) => DrawingKind::MedGas,
                Purpose::Trade(Trade::Electrical) => DrawingKind::Electrical,
                Purpose::Services | Purpose::Coordination => DrawingKind::Coordination,
                Purpose::Structural => DrawingKind::Structural,
                Purpose::FireSafety => DrawingKind::FireSafety,
            }
        })
    }

    /// Is it a plan, cut or seen from above?
    pub fn is_plan(self) -> bool {
        !matches!(
            self,
            DrawingKind::Section | DrawingKind::ThreeD | DrawingKind::Other
        )
    }

    /// Does it stand for a storey?
    pub fn is_storey(self) -> bool {
        self.is_plan()
            && !matches!(
                self,
                DrawingKind::Roof
                    | DrawingKind::RoofFraming
                    | DrawingKind::Site
                    | DrawingKind::Excavation
            )
    }

    /// Does this kind of drawing show category `c` when nobody said
    /// otherwise? Every category has its line here: a new one does not
    /// compile without it.
    pub fn shows(self, c: Category) -> bool {
        use DrawingKind as K;
        match c {
            // the roof's sheet metal belongs to the roof plan and the
            // views from the side (George 2026-12-20, 2026-12-21)
            Category::Gutters | Category::Flashing => !self.is_storey() && self != K::Site,
            // a downpipe is in the plan of each storey it passes
            Category::Downpipes | Category::RoofOutlets => self != K::Site,
            // a storey's plan would draw the krov over its rooms (George
            // 2026-12-08)
            Category::RoofFraming => !self.is_storey(),
            // the ground in the site plan alone (George 2026-12-04), and
            // where it is modelled
            Category::Terrain => !self.is_plan() || matches!(self, K::Site | K::Terrain),
            // the pit and the platforms in the excavation plan alone
            Category::Earthworks => !self.is_plan() || self == K::Excavation,
            // George 2026-12-03: "spevnené plochy chcem kresliť a vidieť
            // iba v situácii"
            // and what else stands round the house
            Category::Paving | Category::Fences => !self.is_plan() || self == K::Site,
            Category::Networks | Category::ExistingBuildings => self == K::Site,
            Category::Walls
            | Category::Slabs
            | Category::Doors
            | Category::Windows
            | Category::Openings
            | Category::FreeMeshes
            | Category::Grids
            | Category::Levels
            | Category::SectionMarks
            | Category::Dimensions
            | Category::Tags
            | Category::Notes
            | Category::Sketches
            | Category::Guides
            | Category::Columns
            | Category::Beams
            | Category::Roofs
            | Category::RoofWindows
            | Category::Soffits
            | Category::Stairs
            | Category::Railings
            | Category::Objects
            | Category::Footings
            | Category::Parts
            | Category::Site
            | Category::Planting
            | Category::Rooms
            | Category::Ceilings
            | Category::Pipes
            | Category::Valves
            | Category::Terminals
            | Category::Other => true,
        }
    }
}

/// A cell of the table changed from its default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingRule {
    pub drawing: DrawingKind,
    pub category: Category,
    pub shown: bool,
}

/// Does `drawing` show `c` by the table with `rules` changed in it?
pub fn shown(rules: &[DrawingRule], drawing: DrawingKind, c: Category) -> bool {
    rules
        .iter()
        .find(|r| r.drawing == drawing && r.category == c)
        .map_or_else(|| drawing.shows(c), |r| r.shown)
}

/// Set a cell; back at its default it is not kept.
pub fn set(rules: &mut Vec<DrawingRule>, drawing: DrawingKind, category: Category, shown: bool) {
    rules.retain(|r| r.drawing != drawing || r.category != category);
    if drawing.shows(category) != shown {
        rules.push(DrawingRule {
            drawing,
            category,
            shown,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_what_george_set() {
        use DrawingKind as K;
        for (c, on) in [
            // plan, plumbing, roof, site, section
            (Category::Downpipes, [true, true, true, false, true]),
            (Category::Gutters, [false, false, true, false, true]),
            (Category::Flashing, [false, false, true, false, true]),
            (Category::Paving, [false, false, false, true, true]),
        ] {
            let kinds = [K::Plan, K::Plumbing, K::Roof, K::Site, K::Section];
            assert_eq!(kinds.map(|k| k.shows(c)), on, "{c:?}");
        }
    }

    #[test]
    fn only_changed_cells_are_kept() {
        let mut r = vec![];
        set(&mut r, DrawingKind::Site, Category::Flashing, true);
        assert!(shown(&r, DrawingKind::Site, Category::Flashing));
        assert!(!shown(&r, DrawingKind::Site, Category::Gutters));
        set(&mut r, DrawingKind::Site, Category::Flashing, false);
        assert!(r.is_empty());
    }
}
