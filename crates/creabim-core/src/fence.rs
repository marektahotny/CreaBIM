//! Fences of a plot (George 2026-12-25: "potrebujeme spraviť nejaké typy
//! oplotení, aby bolo z čoho vyberať"): posts along a path of straight and
//! curved pieces, a low wall of blocks where there is one, what fills the
//! fields between the posts, and the gates in it. Everything a fence is
//! made of is worked out here once ([`Fence::layout`]); its body, its plan
//! and its take-off are read from that.
//!
//! The kinds to pick from take their sizes from makers' data sheets, named
//! at each in [`KINDS`]; the names go no further than this file. The gates'
//! parts and their plan symbols are after Lapin BIM's Gates.cs and
//! GateKinds.cs, used under the MIT License: Copyright (c) 2026 Ciuntuc
//! BIM Studio S.R.L.

use crate::drawpath::DrawnPath;
use crate::members::{Grip, GripMove};
use crate::{Curve, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

fn off(b: &bool) -> bool {
    !*b
}

fn zero(v: &f64) -> bool {
    *v == 0.0
}

fn straight(b: &[f64]) -> bool {
    b.iter().all(|k| *k == 0.0)
}

/// Posts nearer than this are one, and a field shorter than this is shared
/// out with the one before it.
const LEAST_FIELD: f64 = 0.3;
/// The clear height under a swinging leaf (Lapin's gates).
const LEAF_GAP: f64 = 0.05;
/// The same under a sliding one: 85 to 105 mm (Pluhař, self-supporting
/// gate 350–400 × 150 cm).
const SLIDING_GAP: f64 = 0.095;
/// A self-supporting leaf with its counterweight to its passage: 5630 mm
/// for 4000 mm (the same).
const CANTILEVER: f64 = 5.63 / 4.0;
/// A swinging leaf's frame, 60 × 40 mm (Pluhař, two-leaf gate 400 × 150).
const FRAME: (f64, f64) = (0.06, 0.04);
/// The bars of a gate: their size and spacing (Lapin's gates).
const BAR: f64 = 0.02;
const BAR_SPACING: f64 = 0.12;
/// How far apart the rails under upright boards may be (Pilwood: max.
/// 78 cm) and how far a board may pass the last one (max. 15 cm).
const RAIL_APART: f64 = 0.78;
const RAIL_END: f64 = 0.15;
/// A rail under upright boards, 60 × 40 mm (Pilwood).
const RAIL: (f64, f64) = (0.06, 0.04);

/// What the posts are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PostKind {
    /// A rectangular steel or aluminium tube.
    #[default]
    Tube,
    /// A round steel tube.
    Round,
    /// Precast concrete, the infill in its grooves.
    Concrete,
    /// A pillar of fence blocks on the footing.
    Pillar,
}

impl PostKind {
    pub const ALL: [PostKind; 4] = [
        PostKind::Tube,
        PostKind::Round,
        PostKind::Concrete,
        PostKind::Pillar,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PostKind::Tube => "Rectangular metal posts",
            PostKind::Round => "Round metal posts",
            PostKind::Concrete => "Concrete posts",
            PostKind::Pillar => "Pillars of fence blocks",
        }
    }

    /// The sizes one starts with, as in [`KINDS`].
    pub fn usual(self) -> Posts {
        match self {
            PostKind::Tube => STEEL,
            PostKind::Round => Posts {
                kind: PostKind::Round,
                along: 0.048,
                across: 0.048,
                ..STEEL
            },
            PostKind::Concrete => CONCRETE,
            PostKind::Pillar => PILLAR,
        }
    }
}

/// The posts of a fence.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Posts {
    pub kind: PostKind,
    /// The size along the fence; a round one's diameter.
    pub along: f64,
    pub across: f64,
    /// How far a post stands over the fence.
    #[serde(default, skip_serializing_if = "zero")]
    pub over: f64,
    /// How deep a post goes in: under the ground, or into the low wall.
    /// A pillar stands on the footing.
    pub embed: f64,
    /// How deep the infill slides into a post.
    #[serde(default, skip_serializing_if = "zero")]
    pub groove: f64,
}

/// A low wall of fence blocks, or the whole fence of them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockWall {
    /// How many courses of blocks.
    pub courses: u32,
    /// A block: its length, its width across the wall, its height.
    pub block: [f64; 3],
    /// The coping plate on it: its length, width and thickness; a
    /// thickness of 0 for none.
    pub plate: [f64; 3],
    /// The plate of a pillar.
    pub pillar_plate: [f64; 3],
}

impl BlockWall {
    /// A low one of two courses, as in [`KINDS`].
    pub fn low() -> Self {
        BlockWall {
            courses: 2,
            ..BLOCKS
        }
    }

    /// Over the footing.
    pub fn height(&self) -> f64 {
        f64::from(self.courses) * self.block[2] + self.plate[2]
    }
}

/// What is between the posts, over the low wall if there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FenceInfill {
    /// Nothing: a fence all of blocks.
    #[default]
    None,
    /// Concrete slabs slid into the posts' grooves, one on another.
    Slabs { height: f64, thickness: f64 },
    /// Welded panels: upright wires, and level ones single (3D) or in
    /// pairs (2D).
    Panels {
        /// Openings: across, up.
        mesh: [f64; 2],
        upright: f64,
        level: f64,
        #[serde(default, skip_serializing_if = "off")]
        twin: bool,
    },
    /// Chain-link mesh on tension wires.
    ChainLink { mesh: f64, wire: f64 },
    /// Boards lying one over another between the posts.
    Boards {
        width: f64,
        thickness: f64,
        #[serde(default, skip_serializing_if = "zero")]
        gap: f64,
    },
    /// Upright boards on rails.
    Pickets {
        width: f64,
        thickness: f64,
        #[serde(default, skip_serializing_if = "zero")]
        gap: f64,
    },
}

impl FenceInfill {
    /// One of every sort, to pick from, in the sizes of [`KINDS`].
    pub const ALL: [FenceInfill; 7] = [
        FenceInfill::None,
        SLABS,
        PANEL_3D,
        PANEL_2D,
        CHAIN,
        BOARDS,
        PICKETS,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            FenceInfill::None => "None, blocks only",
            FenceInfill::Slabs { .. } => "Concrete slabs slid in",
            FenceInfill::Panels { twin: false, .. } => "Welded panels 3D",
            FenceInfill::Panels { twin: true, .. } => "Welded panels 2D",
            FenceInfill::ChainLink { .. } => "Chain-link mesh",
            FenceInfill::Boards { .. } => "Horizontal boards",
            FenceInfill::Pickets { .. } => "Upright boards",
        }
    }

    pub fn same_sort(&self, o: &FenceInfill) -> bool {
        self.label() == o.label()
    }

    /// It may stand on the ground, its low end showing.
    fn heavy(&self) -> bool {
        matches!(self, FenceInfill::Slabs { .. })
    }
}

/// The footing: a pad under every post or a strip under the wall.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FenceFooting {
    /// Square pads: their side and depth under the ground.
    Pads { side: f64, depth: f64 },
    /// Round ones.
    Holes { diameter: f64, depth: f64 },
    /// A strip: its width, its depth under the ground, and how far it
    /// comes out of it.
    Strip { width: f64, depth: f64, above: f64 },
}

impl FenceFooting {
    /// One of every sort, to pick from, in the sizes of [`KINDS`].
    pub const ALL: [FenceFooting; 3] = [PADS, HOLES, STRIP];

    pub fn label(&self) -> &'static str {
        match self {
            FenceFooting::Pads { .. } => "Square pads",
            FenceFooting::Holes { .. } => "Round drilled holes",
            FenceFooting::Strip { .. } => "Strip footing",
        }
    }

    fn depth(&self) -> f64 {
        match *self {
            FenceFooting::Pads { depth, .. }
            | FenceFooting::Holes { depth, .. }
            | FenceFooting::Strip { depth, .. } => depth,
        }
    }

    fn above(&self) -> f64 {
        match *self {
            FenceFooting::Strip { above, .. } => above,
            _ => 0.0,
        }
    }
}

/// A kind of gate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GateKind {
    /// A pedestrian gate (bránka).
    #[default]
    Wicket,
    /// Two leaves meeting in the middle.
    Double,
    /// A leaf sliding on a track.
    Sliding,
    /// A self-supporting sliding leaf with a counterweight.
    Cantilever,
}

impl GateKind {
    pub const ALL: [GateKind; 4] = [
        GateKind::Wicket,
        GateKind::Double,
        GateKind::Sliding,
        GateKind::Cantilever,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GateKind::Wicket => "Pedestrian gate",
            GateKind::Double => "Two-leaf gate",
            GateKind::Sliding => "Sliding gate on a track",
            GateKind::Cantilever => "Self-supporting sliding gate",
        }
    }

    pub fn slides(self) -> bool {
        matches!(self, GateKind::Sliding | GateKind::Cantilever)
    }

    /// The passage a new one starts with: a pedestrian gate 1000 mm, a
    /// drive 4000 mm (Plotové centrum, catalogue of fencing 2015).
    pub fn width(self) -> f64 {
        match self {
            GateKind::Wicket => 1.0,
            _ => 4.0,
        }
    }
}

/// What fills a gate's leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GateInfill {
    /// As the fence is filled.
    #[default]
    AsFence,
    Bars,
    Slats,
    Mesh,
    Sheet,
}

impl GateInfill {
    pub const ALL: [GateInfill; 5] = [
        GateInfill::AsFence,
        GateInfill::Bars,
        GateInfill::Slats,
        GateInfill::Mesh,
        GateInfill::Sheet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GateInfill::AsFence => "As the fence",
            GateInfill::Bars => "Upright bars",
            GateInfill::Slats => "Horizontal slats",
            GateInfill::Mesh => "Welded mesh",
            GateInfill::Sheet => "Full sheet",
        }
    }
}

/// A gate in a fence (brána, bránka).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gate {
    /// The middle of its passage: the fence's nearest place is where it is.
    pub at: DVec2,
    pub kind: GateKind,
    /// The clear passage between its posts.
    pub width: f64,
    /// Its top over the ground; as high as the fence when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "GateInfill::is_as_fence")]
    pub infill: GateInfill,
    /// It opens, or slides along, to the right of the path; else its left.
    #[serde(default, skip_serializing_if = "off")]
    pub right: bool,
    /// Its hinges, or where it slides to, are at the path's far side.
    #[serde(default, skip_serializing_if = "off")]
    pub far: bool,
    #[serde(default, skip_serializing_if = "off")]
    pub motor: bool,
}

impl GateInfill {
    fn is_as_fence(&self) -> bool {
        *self == GateInfill::AsFence
    }
}

impl Gate {
    pub fn new(at: DVec2, kind: GateKind) -> Self {
        Gate {
            at,
            kind,
            width: kind.width(),
            height: None,
            infill: GateInfill::AsFence,
            right: false,
            far: false,
            motor: false,
        }
    }

    /// Are its hinges, or where it slides to, on the left of who looks the
    /// way it opens?
    pub fn left(&self) -> bool {
        self.far == self.right
    }

    /// How long a sliding leaf is: a self-supporting one with its
    /// counterweight, one on a track 100 mm over each post (Lapin).
    pub fn leaf(&self) -> f64 {
        match self.kind {
            GateKind::Cantilever => self.width * CANTILEVER,
            GateKind::Sliding => self.width + 0.2,
            _ => self.width,
        }
    }
}

/// The colour of the metal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FenceColor {
    #[default]
    Anthracite,
    Green,
    Zinc,
    Brown,
    Black,
}

impl FenceColor {
    pub const ALL: [FenceColor; 5] = [
        FenceColor::Anthracite,
        FenceColor::Green,
        FenceColor::Zinc,
        FenceColor::Brown,
        FenceColor::Black,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FenceColor::Anthracite => "RAL 7016 anthracite",
            FenceColor::Green => "RAL 6005 green",
            FenceColor::Zinc => "Galvanised",
            FenceColor::Brown => "RAL 8017 brown",
            FenceColor::Black => "RAL 9005 black",
        }
    }

    pub fn rgb(self) -> [f32; 3] {
        match self {
            FenceColor::Anthracite => [0.22, 0.24, 0.26],
            FenceColor::Green => [0.06, 0.26, 0.21],
            FenceColor::Zinc => [0.66, 0.68, 0.70],
            FenceColor::Brown => [0.27, 0.20, 0.18],
            FenceColor::Black => [0.06, 0.06, 0.07],
        }
    }
}

/// A fence (oplotenie).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fence {
    pub level: ElementId,
    /// Its middle line.
    pub points: Vec<DVec2>,
    /// How each piece bends, as [`DrawnPath::bulges`]; empty: all straight.
    #[serde(default, skip_serializing_if = "straight")]
    pub bulges: Vec<f64>,
    #[serde(default, skip_serializing_if = "off")]
    pub closed: bool,
    /// The ground above its level, where it takes none from the terrain.
    #[serde(default, skip_serializing_if = "zero")]
    pub base_offset: f64,
    /// Each field stands on the terrain, level, stepping at the posts.
    #[serde(default, skip_serializing_if = "off")]
    pub follow: bool,
    /// Its top over the ground. A fence all of blocks is as high as its
    /// courses make it.
    pub height: f64,
    /// From post to post.
    pub field: f64,
    /// All the fields of a piece equal; else whole ones and a cut one last.
    #[serde(default, skip_serializing_if = "off")]
    pub even: bool,
    pub posts: Posts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<BlockWall>,
    #[serde(default)]
    pub infill: FenceInfill,
    /// The infill's clearance over the ground, the wall or the board.
    #[serde(default, skip_serializing_if = "zero")]
    pub clear: f64,
    /// A concrete board under the infill (podhrabová doska): its height
    /// and thickness; a height of 0 for none.
    #[serde(default, skip_serializing_if = "no_board")]
    pub board: [f64; 2],
    pub footing: FenceFooting,
    /// The side of a gate's posts, where the fence has no pillars.
    pub gate_post: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gates: Vec<Gate>,
    #[serde(default)]
    pub color: FenceColor,
    /// Of its boards, blocks or slabs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
}

fn no_board(b: &[f64; 2]) -> bool {
    b[0] <= 0.0
}

const SLABS: FenceInfill = FenceInfill::Slabs {
    height: 0.5,
    thickness: 0.045,
};
const PANEL_3D: FenceInfill = FenceInfill::Panels {
    mesh: [0.05, 0.2],
    upright: 0.005,
    level: 0.005,
    twin: false,
};
const PANEL_2D: FenceInfill = FenceInfill::Panels {
    mesh: [0.05, 0.2],
    upright: 0.005,
    level: 0.006,
    twin: true,
};
const CHAIN: FenceInfill = FenceInfill::ChainLink {
    mesh: 0.055,
    wire: 0.0025,
};
const BOARDS: FenceInfill = FenceInfill::Boards {
    width: 0.145,
    thickness: 0.023,
    gap: 0.0,
};
const PICKETS: FenceInfill = FenceInfill::Pickets {
    width: 0.12,
    thickness: 0.011,
    gap: 0.02,
};

/// Steel posts of welded panels, 60 × 40 mm, 50 cm longer than the fence is
/// high (Plotové centrum 2015).
const STEEL: Posts = Posts {
    kind: PostKind::Tube,
    along: 0.06,
    across: 0.04,
    over: 0.0,
    embed: 0.5,
    groove: 0.0,
};
/// Diton Style: 100 × 100 mm, 2720 long, at least 600 mm of it in concrete
/// and at most 2100 out.
const CONCRETE: Posts = Posts {
    kind: PostKind::Concrete,
    along: 0.1,
    across: 0.1,
    over: 0.1,
    embed: 0.62,
    groove: 0.025,
};
/// Pillars of two blocks 400 × 200 a course.
const PILLAR: Posts = Posts {
    kind: PostKind::Pillar,
    along: 0.4,
    across: 0.4,
    over: 0.1,
    embed: 0.0,
    groove: 0.0,
};
/// Premac Preblok (typový list 01/2017): block 400 × 200 × 200 mm, plate
/// 400 × 260 × 50, a pillar's plate 460 × 260 × 50, two to a pillar.
const BLOCKS: BlockWall = BlockWall {
    courses: 9,
    block: [0.4, 0.2, 0.2],
    plate: [0.4, 0.26, 0.05],
    pillar_plate: [0.46, 0.26, 0.05],
};
/// The same maker's working procedure (08/2021): the footing's underside
/// at least 80 cm deep, its top at least 50 mm over the ground.
const STRIP: FenceFooting = FenceFooting::Strip {
    width: 0.4,
    depth: 0.8,
    above: 0.05,
};
/// Diton Style: holes 400 × 400 mm or Ø 500, at least 80 cm deep.
const PADS: FenceFooting = FenceFooting::Pads {
    side: 0.4,
    depth: 0.8,
};

/// Plotové systémy, chain-link mesh: Ø 15 to 23 cm, at least 80 cm deep.
const HOLES: FenceFooting = FenceFooting::Holes {
    diameter: 0.23,
    depth: 0.8,
};

/// A kind of fence to pick from.
pub struct FenceKind {
    pub key: &'static str,
    pub label: &'static str,
    /// Where its sizes are from; kept here only (no makers' names in the
    /// program's outputs).
    pub source: &'static str,
    make: fn(&mut Fence),
}

/// The kinds of fence, in the order they are offered.
pub const KINDS: [FenceKind; 11] = [
    FenceKind {
        key: "slabs",
        label: "Concrete, slabs 1850 × 500 slid into posts",
        source: "Diton, plotový systém Style, technický list 171",
        make: |f| {
            f.height = 2.0;
            f.field = 1.9;
            f.infill = SLABS;
            f.posts = CONCRETE;
            f.footing = PADS;
        },
    },
    FenceKind {
        key: "slabs-industrial",
        label: "Concrete, slabs 2505 × 300 slid into posts",
        source: "Lukabeton, technické parametre betónového plotu",
        make: |f| {
            f.height = 2.1;
            f.field = 2.62;
            f.infill = FenceInfill::Slabs {
                height: 0.3,
                thickness: 0.05,
            };
            // two half posts, 2800 mm long
            f.posts = Posts {
                kind: PostKind::Concrete,
                along: 0.19,
                across: 0.16,
                over: 0.0,
                embed: 0.7,
                groove: 0.045,
            };
            f.footing = PADS;
        },
    },
    FenceKind {
        key: "panel-3d",
        label: "Welded panels 3D with a concrete board",
        source: "Plotové centrum, katalog oplocení 2015 (panel 3D, sloupek 60 × 40, podhrabová deska 2450 × 200 × 50)",
        make: |f| {
            // the board 200 mm, the panel 1530 mm
            f.height = 1.73;
            f.field = 2.5;
            f.infill = PANEL_3D;
            f.posts = STEEL;
            f.board = [0.2, 0.05];
            f.footing = PADS;
        },
    },
    FenceKind {
        key: "panel-2d",
        label: "Welded panels 2D with a concrete board",
        source: "Plotové centrum, katalog oplocení 2015 (panel 2D 6/5/6)",
        make: |f| {
            // the board 200 mm, the panel 1630 mm
            f.height = 1.83;
            f.field = 2.5;
            f.infill = PANEL_2D;
            f.posts = STEEL;
            f.board = [0.2, 0.05];
            f.footing = PADS;
        },
    },
    FenceKind {
        key: "chain-link",
        label: "Chain-link mesh on round posts",
        source: "Plotové centrum, katalog oplocení 2015 (55 × 55, drát 2,5; sloupek Ø 48); Plotové systémy, čtyřhranné pletivo: posts 2,5 to 3 m apart, holes at least 80 cm deep, Ø 15 to 23 cm",
        make: |f| {
            f.height = 1.6;
            f.field = 2.5;
            f.infill = CHAIN;
            f.posts = Posts {
                kind: PostKind::Round,
                along: 0.048,
                across: 0.048,
                ..STEEL
            };
            f.clear = 0.05;
            f.footing = HOLES;
        },
    },
    FenceKind {
        key: "blocks",
        label: "Masonry of fence blocks with pillars",
        source: "Premac Preblok, typový list 01/2017 a pracovný postup 08/2021",
        make: |f| {
            f.even = true;
            f.field = 3.6;
            f.posts = PILLAR;
            f.wall = Some(BLOCKS);
            f.footing = STRIP;
        },
    },
    FenceKind {
        key: "low-wall-panel",
        label: "Low block wall, pillars and welded panels 2D",
        source: "Premac Preblok; Plotové centrum 2015 (panel 2D)",
        make: |f| {
            // a panel 1030 mm on the wall
            f.height = 1.53;
            // a panel 2500 mm between pillars 400 mm wide
            f.field = 2.9;
            f.infill = PANEL_2D;
            f.posts = PILLAR;
            f.wall = Some(BlockWall::low());
            f.footing = STRIP;
        },
    },
    FenceKind {
        key: "low-wall-mesh",
        label: "Low block wall, steel posts and chain-link mesh",
        source: "Premac Preblok; Plotové centrum 2015 (pletivo 55 × 55, sloupek Ø 48)",
        make: |f| {
            f.even = true;
            // mesh 1000 mm high on the wall
            f.height = 1.5;
            f.field = 2.5;
            f.infill = CHAIN;
            f.posts = Posts {
                kind: PostKind::Round,
                along: 0.048,
                across: 0.048,
                embed: 0.4,
                ..STEEL
            };
            f.wall = Some(BlockWall::low());
            f.footing = STRIP;
        },
    },
    FenceKind {
        key: "low-wall-boards",
        label: "Low block wall, pillars and horizontal boards",
        source: "Premac Preblok; Woodinox, WPC ploty (doska 145 × 23, stĺpiky 1,45–1,95 m)",
        make: |f| {
            f.even = true;
            // seven boards 10 mm apart on the wall
            f.height = 1.575;
            f.field = 1.95;
            f.infill = FenceInfill::Boards {
                width: 0.145,
                thickness: 0.023,
                gap: 0.01,
            };
            f.posts = PILLAR;
            f.wall = Some(BlockWall::low());
            f.footing = STRIP;
        },
    },
    FenceKind {
        key: "boards",
        label: "Horizontal boards slid into aluminium posts",
        source: "Woodinox, WPC ploty: doska 145 × 23 mm, hliníkový stĺpik 70 × 70, 1,45 to 1,95 m apart; stĺpik 2700 mm: wpcdosky.sk",
        make: |f| {
            f.clear = 0.05;
            // thirteen boards
            f.height = 1.935;
            f.field = 1.8;
            f.infill = BOARDS;
            f.posts = Posts {
                kind: PostKind::Tube,
                along: 0.07,
                across: 0.07,
                over: 0.0,
                embed: 0.75,
                groove: 0.02,
            };
            f.footing = PADS;
        },
    },
    FenceKind {
        key: "pickets",
        label: "Upright boards on rails and steel posts",
        source: "Pilecký Pilwood, návod na montáž (plotovka 120 × 11 mm, 1,5 m long, at least 5 mm apart; rails 60 × 40 mm, 2 m long); posts as for welded panels",
        make: |f| {
            f.clear = 0.05;
            f.height = 1.55;
            f.field = 2.0;
            f.infill = PICKETS;
            f.posts = STEEL;
            f.footing = PADS;
        },
    },
];

impl FenceKind {
    /// Give `f` the sizes of this kind; its path, heights, colour and gates
    /// stay.
    pub fn apply(&self, f: &mut Fence) {
        f.wall = None;
        f.infill = FenceInfill::None;
        f.clear = 0.0;
        f.board = [0.0; 2];
        f.even = false;
        (self.make)(f);
    }
}

/// What a piece of a fence is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FencePart {
    /// Metal posts.
    Post,
    /// Of concrete: posts, slabs, boards under the infill.
    Concrete,
    /// Fence blocks, in a wall or a pillar.
    Blocks,
    /// Coping plates.
    Plate,
    /// Panels and mesh, in a gate's leaf too.
    Mesh,
    Boards,
    /// A gate's leaf and what it hangs or slides on.
    Leaf,
    Motor,
    /// Under the ground.
    Footing,
}

impl FencePart {
    pub const ALL: [FencePart; 9] = [
        FencePart::Post,
        FencePart::Concrete,
        FencePart::Blocks,
        FencePart::Plate,
        FencePart::Mesh,
        FencePart::Boards,
        FencePart::Leaf,
        FencePart::Motor,
        FencePart::Footing,
    ];
}

/// The shape of a piece.
#[derive(Clone, Debug, PartialEq)]
pub enum FenceShape {
    /// An upright prism over a ring in plan, from `z.0` to `z.1`.
    Prism { ring: Vec<DVec2>, z: (f64, f64) },
    /// A stretch of wall or board: its two sides from the start to the end
    /// (left and right points at each), and whether its ends show.
    Run {
        ends: [[DVec2; 2]; 2],
        open: [bool; 2],
        z: (f64, f64),
    },
    /// A wire.
    Wire { a: DVec3, b: DVec3, d: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct FencePiece {
    pub part: FencePart,
    pub shape: FenceShape,
}

/// A post where it stands.
#[derive(Clone, Debug, PartialEq)]
pub struct FencePost {
    pub at: DVec2,
    /// Along the fence there.
    pub dir: DVec2,
    pub kind: PostKind,
    pub along: f64,
    pub across: f64,
    /// It holds a gate.
    pub gate: bool,
    /// The lowest ground at it, its top and its lower end.
    pub ground: f64,
    pub top: f64,
    pub foot: f64,
    /// Which ways a field leaves it.
    ways: Vec<DVec2>,
}

impl FencePost {
    /// From its middle to its face along `d`.
    fn reach(&self, d: DVec2) -> f64 {
        if self.kind == PostKind::Round {
            return self.along / 2.0;
        }
        let v = self.dir.perp();
        let x = self.along / 2.0 / d.dot(self.dir).abs().max(1e-9);
        let y = self.across / 2.0 / d.dot(v).abs().max(1e-9);
        x.min(y)
    }

    fn ring(&self, along: f64, across: f64) -> Vec<DVec2> {
        let (u, v) = (self.dir * along / 2.0, self.dir.perp() * across / 2.0);
        vec![
            self.at - u - v,
            self.at + u - v,
            self.at + u + v,
            self.at - u + v,
        ]
    }
}

/// One field between two posts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FenceField {
    /// The posts at its ends.
    pub posts: [usize; 2],
    /// The clear field, from face to face.
    pub a: DVec2,
    pub b: DVec2,
    /// The lowest ground under it, the ground it is measured from, and its
    /// top.
    pub low: f64,
    pub base: f64,
    pub top: f64,
}

/// A gate where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GatePlace {
    /// Which of the fence's gates.
    pub gate: usize,
    pub posts: [usize; 2],
    /// Its passage, from face to face.
    pub a: DVec2,
    pub b: DVec2,
    pub ground: f64,
    pub top: f64,
}

impl GatePlace {
    pub fn dir(&self) -> DVec2 {
        (self.b - self.a).normalize_or(DVec2::X)
    }

    pub fn width(&self) -> f64 {
        self.a.distance(self.b)
    }
}

/// A fence worked out: its posts, fields and gates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FenceLayout {
    pub posts: Vec<FencePost>,
    pub fields: Vec<FenceField>,
    pub gates: Vec<GatePlace>,
    /// Along the path.
    pub length: f64,
    /// Gates with no room for them.
    pub unplaced: usize,
    /// It should follow the terrain and lies partly beside it.
    pub adrift: bool,
}

/// A line of its bill of materials.
#[derive(Clone, Debug, PartialEq)]
pub struct FenceItem {
    pub label: String,
    pub count: usize,
    pub length: f64,
    pub area: f64,
    pub volume: f64,
}

/// What a grip of one sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FenceGrip {
    Point(usize),
    Middle(usize),
    Gate(usize),
    Height,
}

/// The ground under a fence: the model's terrains, gathered once.
struct Ground<'a> {
    own: f64,
    terrains: Vec<(&'a crate::site::Site, f64)>,
    follow: bool,
}

impl<'a> Ground<'a> {
    fn new(model: &'a Model, f: &Fence) -> Self {
        let own = crate::members::elevation(model, f.level) + f.base_offset;
        let terrains = if f.follow {
            model
                .iter()
                .filter_map(|e| match &e.kind {
                    ElementKind::Site(s)
                        if matches!(s.form, crate::site::SiteForm::Terrain { .. }) =>
                    {
                        Some((s, crate::members::elevation(model, s.level)))
                    }
                    _ => None,
                })
                .collect()
        } else {
            vec![]
        };
        Ground {
            own,
            terrains,
            follow: f.follow,
        }
    }

    fn at(&self, p: DVec2) -> Option<f64> {
        if !self.follow {
            return Some(self.own);
        }
        self.terrains
            .iter()
            .filter_map(|(s, z)| match &s.form {
                crate::site::SiteForm::Terrain { boundary, .. }
                    if crate::polygon::contains(boundary, p) =>
                {
                    Some(z + s.ground_at(p))
                }
                _ => None,
            })
            .reduce(f64::max)
    }

    /// The lowest and highest ground from `a` to `b`; false with it when
    /// some of it has none.
    fn span(&self, a: DVec2, b: DVec2) -> (f64, f64, bool) {
        if !self.follow {
            return (self.own, self.own, true);
        }
        let n = (a.distance(b) / 0.5).ceil().clamp(1.0, 40.0) as usize;
        let read: Vec<f64> = (0..=n)
            .filter_map(|i| self.at(a.lerp(b, i as f64 / n as f64)))
            .collect();
        match read.iter().copied().reduce(f64::min) {
            Some(lo) => (
                lo,
                read.iter().copied().fold(lo, f64::max),
                read.len() == n + 1,
            ),
            None => (self.own, self.own, false),
        }
    }
}

fn arc_length(c: &Curve) -> f64 {
    match *c {
        Curve::Line(a, b) => a.distance(b),
        Curve::Arc { radius, sweep, .. } => radius * sweep.abs(),
    }
}

/// The nearest place of a curve to `p`, as a part of the way along it.
fn nearest(c: &Curve, p: DVec2) -> (f64, f64) {
    let t = match *c {
        Curve::Line(a, b) => {
            let d = b - a;
            ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)
        }
        Curve::Arc { .. } => {
            let far = |t: f64| c.at(t).distance(p);
            let n = 64;
            let best = (0..=n)
                .map(|i| f64::from(i) / f64::from(n))
                .min_by(|a, b| far(*a).total_cmp(&far(*b)))
                .unwrap_or(0.0);
            let (mut lo, mut hi) = ((best - 1.0 / 64.0).max(0.0), (best + 1.0 / 64.0).min(1.0));
            for _ in 0..40 {
                let (a, b) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
                if far(a) < far(b) {
                    hi = b;
                } else {
                    lo = a;
                }
            }
            (lo + hi) / 2.0
        }
    };
    (t, c.at(t).distance(p))
}

/// How long the fields between two posts `len` apart are.
fn divide(len: f64, field: f64, even: bool) -> Vec<f64> {
    if len < 1e-6 {
        return vec![];
    }
    let n = ((len / field) - 1e-6).ceil().max(1.0) as usize;
    if even {
        return vec![len / n as f64; n];
    }
    let mut out = vec![field; n - 1];
    let rest = len - field * (n - 1) as f64;
    match out.last_mut() {
        // a sliver is shared out with the field before it
        Some(l) if rest < LEAST_FIELD => {
            *l = (*l + rest) / 2.0;
            let l = *l;
            out.push(l);
        }
        _ => out.push(rest),
    }
    out
}

impl Fence {
    pub fn new(level: ElementId, path: DrawnPath) -> Self {
        let mut f = Fence {
            level,
            bulges: if straight(&path.bulges) {
                vec![]
            } else {
                path.bulges
            },
            points: path.points,
            closed: path.closed,
            base_offset: 0.0,
            follow: false,
            height: 1.8,
            field: 2.5,
            even: false,
            posts: STEEL,
            wall: None,
            infill: FenceInfill::None,
            clear: 0.0,
            board: [0.0; 2],
            footing: PADS,
            // at least 100 × 100 mm (Pluhař)
            gate_post: 0.1,
            gates: vec![],
            color: FenceColor::default(),
            material: None,
        };
        KINDS[0].apply(&mut f);
        f
    }

    pub fn path(&self) -> DrawnPath {
        DrawnPath {
            points: self.points.clone(),
            bulges: self.bulges.clone(),
            closed: self.closed,
        }
    }

    /// The kind whose sizes it has, if any: its height, colour, courses and
    /// how its fields are shared out may be its own.
    pub fn kind(&self) -> Option<&'static FenceKind> {
        KINDS.iter().find(|k| {
            let mut f = self.clone();
            k.apply(&mut f);
            (f.height, f.even) = (self.height, self.even);
            if let (Some(a), Some(b)) = (&mut f.wall, &self.wall) {
                a.courses = b.courses;
            }
            f == *self
        })
    }

    /// Its top over the ground: a fence all of blocks by its courses.
    pub fn top(&self) -> f64 {
        match (&self.wall, &self.infill) {
            (Some(w), FenceInfill::None) => self.footing.above() + w.height(),
            _ => self.height,
        }
    }

    /// Make it `h` high; one all of blocks by whole courses.
    pub fn set_top(&mut self, h: f64) {
        let above = self.footing.above();
        match (&mut self.wall, &self.infill) {
            (Some(w), FenceInfill::None) => {
                let n = ((h - above - w.plate[2]) / w.block[2]).round();
                w.courses = n.clamp(1.0, 50.0) as u32;
            }
            _ => self.height = h.max(0.3),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let need = if self.closed && straight(&self.bulges) {
            3
        } else {
            2
        };
        if self.points.len() < need {
            return Err("a fence's path needs two points".into());
        }
        if self.points.iter().any(|p| !p.is_finite())
            || self.bulges.iter().any(|k| !k.is_finite())
            || self.gates.iter().any(|g| !g.at.is_finite())
        {
            return Err("a fence's points must be finite".into());
        }
        if self
            .path()
            .pieces()
            .iter()
            .any(|(a, b, _)| a.distance(*b) < 0.01)
        {
            return Err("two points of a fence are in one place".into());
        }
        let at_least = |v: f64, lo: f64| v.is_finite() && v >= lo;
        if !at_least(self.field, 0.3) || !at_least(self.height, 0.1) {
            return Err("a fence's height and fields must be 10 and 30 cm or more".into());
        }
        if self.gates.iter().any(|g| !at_least(g.width, 0.3)) {
            return Err("a gate must be 30 cm wide or more".into());
        }
        let mut sizes = vec![self.posts.along, self.posts.across, self.gate_post];
        if let Some(w) = &self.wall {
            sizes.extend(w.block);
            sizes.extend([w.plate[0], w.plate[1]]);
            sizes.extend([w.pillar_plate[0], w.pillar_plate[1]]);
        }
        sizes.extend(match self.infill {
            FenceInfill::None => vec![],
            FenceInfill::Slabs { height, thickness } => vec![height, thickness],
            FenceInfill::Panels {
                mesh,
                upright,
                level,
                ..
            } => vec![mesh[0], mesh[1], upright, level],
            FenceInfill::ChainLink { mesh, wire } => vec![mesh, wire],
            FenceInfill::Boards {
                width, thickness, ..
            }
            | FenceInfill::Pickets {
                width, thickness, ..
            } => vec![width, thickness],
        });
        if sizes.iter().any(|v| !at_least(*v, 0.001)) {
            return Err("a fence's parts must have a size".into());
        }
        let rest = [
            self.posts.over,
            self.posts.embed,
            self.posts.groove,
            self.clear,
            self.board[0],
            self.board[1],
            self.footing.depth(),
            self.footing.above(),
        ];
        if rest.iter().any(|v| !at_least(*v, 0.0)) || !self.base_offset.is_finite() {
            return Err("a fence's sizes cannot be negative".into());
        }
        Ok(())
    }

    /// Is there terrain in the model under any of it?
    pub fn over_terrain(&self, model: &Model) -> bool {
        let mut f = self.clone();
        f.follow = true;
        let ground = Ground::new(model, &f);
        f.path()
            .pieces()
            .into_iter()
            .map(|(a, b, k)| Curve::arc(a, b, k))
            .any(|c| (0..=8).any(|i| ground.at(c.at(f64::from(i) / 8.0)).is_some()))
    }

    fn pillars(&self) -> bool {
        self.posts.kind == PostKind::Pillar
    }

    /// Its posts, fields and gates.
    pub fn layout(&self, model: &Model) -> FenceLayout {
        let ground = Ground::new(model, self);
        let curves: Vec<Curve> = self
            .path()
            .pieces()
            .into_iter()
            .map(|(a, b, k)| Curve::arc(a, b, k))
            .collect();
        let mut out = FenceLayout {
            length: curves.iter().map(arc_length).sum(),
            ..Default::default()
        };
        // every gate to the piece it is nearest to
        let mut held: Vec<Vec<(f64, usize)>> = vec![vec![]; curves.len()];
        for (i, g) in self.gates.iter().enumerate() {
            let best = curves
                .iter()
                .enumerate()
                .map(|(k, c)| {
                    let (t, d) = nearest(c, g.at);
                    (k, t * arc_length(c), d)
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            if let Some((k, s, _)) = best {
                held[k].push((s, i));
            }
        }
        // where along each piece a post stands and what runs on from it
        for (c, gates) in curves.iter().zip(&mut held) {
            let len = arc_length(c);
            gates.sort_by(|a, b| a.0.total_cmp(&b.0));
            let wide = if self.pillars() {
                self.posts.along
            } else {
                self.gate_post
            };
            // from the last backwards they need this much room
            let need = |i: usize| self.gates[i].width + wide;
            let mut spans: Vec<(f64, f64, usize)> = vec![];
            let mut from = 0.0;
            for (k, (s, i)) in gates.iter().enumerate() {
                // one longer than the whole piece claims none of it
                let after: f64 = gates[k + 1..]
                    .iter()
                    .map(|g| need(g.1))
                    .filter(|w| *w <= len)
                    .sum();
                let w = need(*i);
                if from + w > len - after + 1e-6 {
                    out.unplaced += 1;
                    continue;
                }
                let mut a = (s - w / 2.0).clamp(from, (len - after - w).max(from));
                // no sliver of a field beside it
                if a - from < LEAST_FIELD {
                    a = from;
                }
                if len - (a + w) < LEAST_FIELD {
                    a = (len - w).max(from);
                }
                spans.push((a, a + w, *i));
                from = a + w;
            }
            let point = |s: f64| c.at((s / len.max(1e-9)).clamp(0.0, 1.0));
            let mut s = 0.0;
            for next in spans.iter().map(Some).chain([None]) {
                let to = next.map_or(len, |g| g.0);
                for l in divide(to - s, self.field, self.even) {
                    self.add_field(&mut out, &ground, point(s), point(s + l));
                    s += l;
                }
                s = to;
                if let Some((a, b, i)) = next {
                    self.add_gate(&mut out, &ground, point(*a), point(*b), *i);
                    s = *b;
                }
            }
        }
        self.settle(&mut out);
        out
    }

    /// The post at `p`, a new one where there is none.
    fn post(&self, out: &mut FenceLayout, p: DVec2, dir: DVec2, gate: bool) -> usize {
        let i = out
            .posts
            .iter()
            .position(|q| q.at.distance(p) < 0.02)
            .unwrap_or_else(|| {
                out.posts.push(FencePost {
                    at: p,
                    dir,
                    kind: self.posts.kind,
                    along: self.posts.along,
                    across: self.posts.across,
                    gate: false,
                    ground: f64::MAX,
                    top: f64::MIN,
                    foot: 0.0,
                    ways: vec![],
                });
                out.posts.len() - 1
            });
        if gate && !out.posts[i].gate {
            let q = &mut out.posts[i];
            q.gate = true;
            if !self.pillars() {
                q.kind = PostKind::Tube;
                (q.along, q.across) = (self.gate_post, self.gate_post);
                q.dir = dir;
            }
        }
        i
    }

    fn add_field(&self, out: &mut FenceLayout, ground: &Ground, a: DVec2, b: DVec2) {
        let dir = (b - a).normalize_or(DVec2::X);
        let (i, j) = (self.post(out, a, dir, false), self.post(out, b, dir, false));
        let (low, high, whole) = ground.span(a, b);
        out.adrift |= !whole;
        // slabs and a board under the infill go into the ground at its
        // high end, all else keeps clear of it
        let base = if self.infill.heavy() || self.board[0] > 0.0 {
            low
        } else {
            high
        };
        let top = base + self.top();
        for (k, way) in [(i, dir), (j, -dir)] {
            let p = &mut out.posts[k];
            p.ways.push(way);
            p.ground = p.ground.min(low);
            p.top = p.top.max(top);
        }
        out.fields.push(FenceField {
            posts: [i, j],
            a,
            b,
            low,
            base,
            top,
        });
    }

    fn add_gate(&self, out: &mut FenceLayout, ground: &Ground, a: DVec2, b: DVec2, gate: usize) {
        let dir = (b - a).normalize_or(DVec2::X);
        let (i, j) = (self.post(out, a, dir, true), self.post(out, b, dir, true));
        let (low, high, whole) = ground.span(a, b);
        out.adrift |= !whole;
        let top = high + self.gates[gate].height.unwrap_or(self.top());
        for k in [i, j] {
            let p = &mut out.posts[k];
            p.ground = p.ground.min(low);
            p.top = p.top.max(top);
        }
        out.gates.push(GatePlace {
            gate,
            posts: [i, j],
            a,
            b,
            ground: high,
            top,
        });
    }

    /// The posts' heights and the clear fields between their faces.
    fn settle(&self, out: &mut FenceLayout) {
        for p in &mut out.posts {
            p.top += self.posts.over;
            p.foot = match (&self.wall, p.kind) {
                // whole courses on the footing, its plate on them
                (w, PostKind::Pillar) => {
                    let foot = p.ground + self.footing.above();
                    let (h, plate) = w.map_or((0.2, 0.0), |w| (w.block[2], w.pillar_plate[2]));
                    let n = ((p.top - plate - foot) / h - 1e-6).ceil().max(1.0);
                    p.top = foot + n * h + plate;
                    foot
                }
                // set into the low wall, a gate's into the ground
                (Some(w), _) if !p.gate => (p.ground + self.footing.above() + w.height()
                    - self.posts.embed)
                    .max(p.ground - self.footing.depth()),
                _ => p.ground - self.posts.embed.max(if p.gate { 0.5 } else { 0.0 }),
            };
        }
        let posts = &out.posts;
        let clear = |[i, j]: [usize; 2], a: &mut DVec2, b: &mut DVec2| {
            let d = (*b - *a).normalize_or(DVec2::X);
            *a += d * posts[i].reach(d);
            *b -= d * posts[j].reach(d);
        };
        for f in &mut out.fields {
            clear(f.posts, &mut f.a, &mut f.b);
        }
        for g in &mut out.gates {
            clear(g.posts, &mut g.a, &mut g.b);
        }
    }

    /// Everything it is made of, piece by piece.
    pub fn pieces(&self, model: &Model) -> Vec<FencePiece> {
        self.pieces_of(&self.layout(model))
    }

    /// What one of its gates is made of: the leaves, what they slide on
    /// and the motor. Its posts are the fence's.
    pub fn pieces_of_gate(&self, lay: &FenceLayout, place: &GatePlace) -> Vec<FencePiece> {
        let mut out = vec![];
        self.gate_pieces(lay, place, &mut out);
        out
    }

    pub fn pieces_of(&self, lay: &FenceLayout) -> Vec<FencePiece> {
        let mut out = vec![];
        for p in &lay.posts {
            self.post_pieces(p, &mut out);
        }
        for f in &lay.fields {
            if f.a.distance(f.b) > 0.01 && (f.b - f.a).dot(self.axis(lay, f)) > 0.0 {
                self.field_pieces(lay, f, &mut out);
            }
        }
        for g in &lay.gates {
            self.gate_pieces(lay, g, &mut out);
        }
        out
    }

    /// From post to post along a field.
    fn axis(&self, lay: &FenceLayout, f: &FenceField) -> DVec2 {
        lay.posts[f.posts[1]].at - lay.posts[f.posts[0]].at
    }

    fn post_pieces(&self, p: &FencePost, out: &mut Vec<FencePiece>) {
        let mut push = |part, ring, z: (f64, f64)| {
            if z.1 - z.0 > 1e-4 {
                out.push(FencePiece {
                    part,
                    shape: FenceShape::Prism { ring, z },
                });
            }
        };
        let circle = |d: f64, n: usize| -> Vec<DVec2> {
            (0..n)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / n as f64;
                    p.at + DVec2::from_angle(a) * (d / 2.0)
                })
                .collect()
        };
        let plain = p.ring(p.along, p.across);
        match p.kind {
            PostKind::Round => push(FencePart::Post, circle(p.along, 12), (p.foot, p.top)),
            PostKind::Tube => push(FencePart::Post, plain, (p.foot, p.top)),
            PostKind::Concrete => push(FencePart::Concrete, self.grooved(p), (p.foot, p.top)),
            PostKind::Pillar => {
                let plate = self.wall.map_or([0.0; 3], |w| w.pillar_plate);
                let under = p.top - plate[2];
                push(FencePart::Blocks, plain, (p.foot, under));
                // plates side by side, as many as cover it
                let n = (p.across / plate[1].max(0.05)).ceil();
                push(
                    FencePart::Plate,
                    p.ring(plate[0], n * plate[1]),
                    (under, p.top),
                );
            }
        }
        let bottom = p.ground - self.footing.depth();
        match self.footing {
            FenceFooting::Pads { side, .. } => {
                push(FencePart::Footing, p.ring(side, side), (bottom, p.ground));
            }
            FenceFooting::Holes { diameter, .. } => {
                push(FencePart::Footing, circle(diameter, 16), (bottom, p.ground))
            }
            FenceFooting::Strip { width, above, .. } => {
                let side = width.max(p.along);
                push(
                    FencePart::Footing,
                    p.ring(side, side.max(p.across)),
                    (bottom, p.ground + above),
                );
            }
        }
    }

    /// A concrete post's outline with its grooves towards its fields.
    fn grooved(&self, p: &FencePost) -> Vec<DVec2> {
        let t = match self.infill {
            FenceInfill::Slabs { thickness, .. } | FenceInfill::Boards { thickness, .. } => {
                thickness
            }
            _ => 0.0,
        };
        let deep = self.posts.groove;
        let corners = p.ring(p.along, p.across);
        if t <= 0.0 || deep <= 0.0 {
            return corners;
        }
        let half = t / 2.0 + 0.0025;
        let mut out = vec![];
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            out.push(a);
            let side = (b - a).normalize_or_zero();
            let n = -side.perp();
            if p.ways.iter().any(|w| w.dot(n) > 0.95) && a.distance(b) > 2.0 * half + 0.01 {
                let m = (a + b) / 2.0;
                // a hair wider at its lips, a hair in: no three corners
                // of the outline in one line, which its ends' triangles
                // would not take
                let lip = half + 0.0005;
                let face = m - n * 0.0002;
                let half = half - 0.0007;
                out.extend([
                    face - side * lip,
                    m - side * half - n * deep,
                    m + side * half - n * deep,
                    face + side * lip,
                ]);
            }
        }
        out
    }

    /// How a wall `width` wide lies along a field, mitred with the fields
    /// it meets; a pillar ends it square at its face.
    fn run(&self, lay: &FenceLayout, f: &FenceField, width: f64, over: f64) -> FenceShape {
        let d = self.axis(lay, f).normalize_or(DVec2::X);
        let n = d.perp();
        let mut open = [true; 2];
        let mut side = |k: usize| -> [DVec2; 2] {
            let p = &lay.posts[f.posts[k]];
            let out = if k == 0 { d } else { -d };
            if p.kind == PostKind::Pillar {
                open[k] = false;
                let at = if k == 0 { f.a } else { f.b };
                return [at + n * width / 2.0, at - n * width / 2.0];
            }
            let other = p.ways.iter().find(|w| w.distance(out) > 1e-6);
            match other.filter(|_| p.ways.len() == 2) {
                Some(w) => {
                    open[k] = false;
                    // the other field's way, turned to run on along this one
                    let m = if k == 0 { -*w } else { *w }.perp();
                    let way = ((n + m) / (1.0 + n.dot(m)).max(0.1)).clamp_length_max(4.0);
                    [p.at + way * width / 2.0, p.at - way * width / 2.0]
                }
                None => {
                    // round the post at the fence's end
                    let at = p.at - out * (p.reach(d) + over);
                    [at + n * width / 2.0, at - n * width / 2.0]
                }
            }
        };
        let ends = [side(0), side(1)];
        FenceShape::Run {
            ends,
            open,
            z: (0.0, 0.0),
        }
    }

    fn field_pieces(&self, lay: &FenceLayout, f: &FenceField, out: &mut Vec<FencePiece>) {
        let d = (f.b - f.a).normalize_or(DVec2::X);
        let n = d.perp();
        let len = f.a.distance(f.b);
        // across the fence: x along the clear field, y to its left
        let flat = |x: (f64, f64), y: (f64, f64)| {
            let at = |x: f64, y: f64| f.a + d * x + n * y;
            vec![at(x.0, y.0), at(x.1, y.0), at(x.1, y.1), at(x.0, y.1)]
        };
        let bar = |part, x: (f64, f64), y: (f64, f64), z: (f64, f64)| FencePiece {
            part,
            shape: FenceShape::Prism {
                ring: flat(x, y),
                z,
            },
        };
        let run = |part, width: f64, z: (f64, f64)| {
            let mut shape = self.run(lay, f, width, 0.0);
            if let FenceShape::Run { z: own, .. } = &mut shape {
                *own = z;
            }
            FencePiece { part, shape }
        };
        if let FenceFooting::Strip {
            width,
            depth,
            above,
        } = self.footing
        {
            out.push(run(
                FencePart::Footing,
                width,
                (f.low - depth, f.low + above),
            ));
        }
        let mut z0 = f.base;
        if let Some(w) = &self.wall {
            // on uneven ground more courses under the same crown
            let foot = f.low + self.footing.above();
            z0 = f.base + self.footing.above() + w.height();
            let under = z0 - w.plate[2];
            out.push(run(FencePart::Blocks, w.block[1], (foot, under)));
            if w.plate[2] > 0.0 {
                out.push(run(FencePart::Plate, w.plate[1], (under, z0)));
            }
        }
        if self.board[0] > 0.0 {
            let t = self.board[1] / 2.0;
            out.push(bar(
                FencePart::Concrete,
                (0.0, len),
                (-t, t),
                (z0, z0 + self.board[0]),
            ));
            z0 += self.board[0];
        }
        z0 += self.clear;
        let h = f.top - z0;
        if h < 0.02 {
            return;
        }
        // what slides into the posts goes on into their grooves, where
        // they have them
        let into = |k: usize| {
            let p = &lay.posts[f.posts[k]];
            match p.kind {
                PostKind::Concrete | PostKind::Tube if !p.gate => self.posts.groove,
                _ => 0.0,
            }
        };
        match self.infill {
            FenceInfill::None => {}
            FenceInfill::Slabs { height, thickness } => {
                let t = thickness / 2.0;
                let x = (-into(0), len + into(1));
                for (lo, hi) in stacked(h, height, 0.0) {
                    out.push(bar(FencePart::Concrete, x, (-t, t), (z0 + lo, z0 + hi)));
                }
            }
            FenceInfill::Boards {
                width,
                thickness,
                gap,
            } => {
                let t = thickness / 2.0;
                let x = (-into(0), len + into(1));
                for (lo, hi) in stacked(h, width, gap) {
                    out.push(bar(FencePart::Boards, x, (-t, t), (z0 + lo, z0 + hi)));
                }
            }
            FenceInfill::Pickets {
                width,
                thickness,
                gap,
            } => {
                let (rh, rd) = RAIL;
                for z in rails(h) {
                    out.push(bar(
                        FencePart::Post,
                        (0.0, len),
                        (-rd / 2.0, rd / 2.0),
                        (z0 + z - rh / 2.0, z0 + z + rh / 2.0),
                    ));
                }
                for (a, b) in spread(len, width, gap) {
                    out.push(bar(
                        FencePart::Boards,
                        (a, b),
                        (rd / 2.0, rd / 2.0 + thickness),
                        (z0, f.top),
                    ));
                }
            }
            FenceInfill::Panels { .. } | FenceInfill::ChainLink { .. } => {
                let at = |x: f64, y: f64, z: f64| (f.a + d * x + n * y).extend(z);
                mesh(
                    &self.infill,
                    (0.0, len),
                    (z0, f.top),
                    &at,
                    FencePart::Mesh,
                    out,
                );
            }
        }
    }

    /// What fills a gate: its own choice, or the like of the fence.
    pub fn gate_infill(&self, g: &Gate) -> GateInfill {
        match (g.infill, &self.infill) {
            (GateInfill::AsFence, FenceInfill::Panels { .. } | FenceInfill::ChainLink { .. }) => {
                GateInfill::Mesh
            }
            (GateInfill::AsFence, FenceInfill::Boards { .. }) => GateInfill::Slats,
            (GateInfill::AsFence, FenceInfill::Pickets { .. }) => GateInfill::AsFence,
            (GateInfill::AsFence, _) => GateInfill::Bars,
            (own, _) => own,
        }
    }

    /// The side a sliding leaf runs on, as an offset to the left.
    pub fn slide_offset(&self, lay: &FenceLayout, place: &GatePlace) -> f64 {
        let g = &self.gates[place.gate];
        let deep = place
            .posts
            .iter()
            .map(|i| lay.posts[*i].across)
            .fold(0.0, f64::max);
        let y = deep / 2.0 + 0.03 + FRAME.0 / 2.0;
        if g.right {
            -y
        } else {
            y
        }
    }

    fn gate_pieces(&self, lay: &FenceLayout, place: &GatePlace, out: &mut Vec<FencePiece>) {
        let g = &self.gates[place.gate];
        // seen from its hinges, or from where it parks
        let (from, d) = if g.far {
            (place.b, -place.dir())
        } else {
            (place.a, place.dir())
        };
        let n = place.dir().perp();
        let w = place.width();
        let at = |x: f64, y: f64| from + d * x + n * y;
        let y = if g.kind.slides() {
            self.slide_offset(lay, place)
        } else {
            0.0
        };
        let gap = if g.kind.slides() {
            SLIDING_GAP
        } else {
            LEAF_GAP
        };
        let z = (place.ground + gap, place.top);
        let bar = |part, x: (f64, f64), y: (f64, f64), z: (f64, f64)| FencePiece {
            part,
            shape: FenceShape::Prism {
                ring: vec![at(x.0, y.0), at(x.1, y.0), at(x.1, y.1), at(x.0, y.1)],
                z,
            },
        };
        let mut leaf = |x0: f64, x1: f64| {
            let (fw, fd) = FRAME;
            if x1 - x0 < 2.0 * fw + 0.05 || z.1 - z.0 < 2.0 * fw + 0.05 {
                return;
            }
            let deep = (y - fd / 2.0, y + fd / 2.0);
            for x in [(x0, x0 + fw), (x1 - fw, x1)] {
                out.push(bar(FencePart::Leaf, x, deep, z));
            }
            let (ix, iz) = ((x0 + fw, x1 - fw), (z.0 + fw, z.1 - fw));
            for z in [(z.0, z.0 + fw), (z.1 - fw, z.1)] {
                out.push(bar(FencePart::Leaf, ix, deep, z));
            }
            let len = ix.1 - ix.0;
            match self.gate_infill(g) {
                GateInfill::Bars => {
                    let b = BAR / 2.0;
                    let k = (len / BAR_SPACING).floor().max(1.0) as usize;
                    for i in 1..=k {
                        let x = ix.0 + len * i as f64 / (k + 1) as f64;
                        out.push(bar(FencePart::Leaf, (x - b, x + b), (y - b, y + b), iz));
                    }
                }
                GateInfill::Slats => {
                    let (width, thick, gap, part) = match self.infill {
                        FenceInfill::Boards {
                            width,
                            thickness,
                            gap,
                        } => (width, thickness, gap, FencePart::Boards),
                        // a slat takes 0.7 of its spacing (Lapin)
                        _ => (BAR_SPACING * 0.7, 0.024, BAR_SPACING * 0.3, FencePart::Leaf),
                    };
                    for (lo, hi) in stacked(iz.1 - iz.0, width, gap) {
                        out.push(bar(
                            part,
                            ix,
                            (y - thick / 2.0, y + thick / 2.0),
                            (iz.0 + lo, iz.0 + hi),
                        ));
                    }
                }
                GateInfill::Mesh => {
                    let fill = match self.infill {
                        i @ (FenceInfill::Panels { .. } | FenceInfill::ChainLink { .. }) => i,
                        _ => PANEL_2D,
                    };
                    let p = |x: f64, dy: f64, z: f64| at(x, y + dy).extend(z);
                    mesh(&fill, ix, iz, &p, FencePart::Mesh, out);
                }
                GateInfill::Sheet => {
                    out.push(bar(FencePart::Leaf, ix, (y - 0.002, y + 0.002), iz));
                }
                // upright boards on the frame's face
                GateInfill::AsFence => {
                    if let FenceInfill::Pickets {
                        width,
                        thickness,
                        gap,
                    } = self.infill
                    {
                        for (a, b) in spread(x1 - x0, width, gap) {
                            out.push(bar(
                                FencePart::Boards,
                                (x0 + a, x0 + b),
                                (y + fd / 2.0, y + fd / 2.0 + thickness),
                                z,
                            ));
                        }
                    }
                }
            }
        };
        match g.kind {
            GateKind::Wicket => leaf(0.01, w - 0.01),
            GateKind::Double => {
                leaf(0.01, w / 2.0 - 0.005);
                leaf(w / 2.0 + 0.005, w - 0.01);
            }
            // closed, its tail past the post it parks at
            GateKind::Sliding => leaf(-0.1, w + 0.1),
            GateKind::Cantilever => {
                let l = w * CANTILEVER;
                leaf(w + 0.1 - l, w + 0.1);
            }
        }
        let side = if g.right { -1.0 } else { 1.0 };
        let ground = place.ground;
        let across = |a: f64, b: f64| (a.min(b), a.max(b));
        match g.kind {
            GateKind::Sliding => out.push(bar(
                FencePart::Leaf,
                (-g.leaf(), w + 0.1),
                (y - 0.015, y + 0.015),
                (ground, ground + 0.03),
            )),
            // the two carriages it rides on
            GateKind::Cantilever => {
                let tail = w * (CANTILEVER - 1.0);
                for x in [0.35, (tail - 0.25).max(0.7)] {
                    out.push(bar(
                        FencePart::Leaf,
                        (-x - 0.15, -x + 0.15),
                        (y - 0.06, y + 0.06),
                        (ground, z.0),
                    ));
                }
            }
            _ => {}
        }
        // sizes of a motor after Lapin's gates
        if g.motor && g.kind.slides() {
            let y = y + side * 0.17;
            out.push(bar(
                FencePart::Motor,
                (-0.9, -0.6),
                (y - 0.12, y + 0.12),
                (ground, ground + 0.35),
            ));
        } else if g.motor {
            let y = across(side * FRAME.1 / 2.0, side * (FRAME.1 / 2.0 + 0.1));
            let mid = (z.0 + z.1) / 2.0;
            let l = (w * 0.3).min(0.9);
            out.push(bar(
                FencePart::Motor,
                (0.02, l),
                y,
                (mid - 0.05, mid + 0.05),
            ));
            if g.kind == GateKind::Double {
                out.push(bar(
                    FencePart::Motor,
                    (w - l, w - 0.02),
                    y,
                    (mid - 0.05, mid + 0.05),
                ));
            }
        }
    }

    /// What it takes, for the take-off: each sort of part by its size.
    pub fn bill(&self, model: &Model) -> Vec<FenceItem> {
        let lay = self.layout(model);
        let tr = crate::words::tr;
        let mm = |v: f64| (v * 1000.0).round() as i64;
        let tenth = |v: f64| crate::flashing::num((v * 10000.0).round() / 10.0);
        let mut out: Vec<FenceItem> = vec![];
        let mut add = |label: String, count: usize, length: f64, area: f64, volume: f64| {
            if count == 0 {
                return;
            }
            match out.iter_mut().find(|i| i.label == label) {
                Some(i) => {
                    i.count += count;
                    i.length += length;
                    i.area += area;
                    i.volume += volume;
                }
                None => out.push(FenceItem {
                    label,
                    count,
                    length,
                    area,
                    volume,
                }),
            }
        };
        let long = |f: &FenceField| f.a.distance(f.b);
        // the posts by kind and length, to the centimetre
        for p in &lay.posts {
            let l = ((p.top - p.foot) * 100.0).round() / 100.0;
            let name = match (p.kind, p.gate) {
                (PostKind::Pillar, _) => continue,
                (_, true) => tr("Gate post"),
                (PostKind::Concrete, _) => tr("Concrete fence post"),
                _ => tr("Metal fence post"),
            };
            let size = match p.kind {
                PostKind::Round => format!("Ø {}", mm(p.along)),
                _ => format!("{} × {}", mm(p.along), mm(p.across)),
            };
            let label = format!("{name} {size}, {} {} mm", tr("l."), mm(l));
            add(label, 1, l, 0.0, 0.0);
        }
        if let Some(w) = &self.wall {
            let [bl, bw, bh] = w.block;
            let mut face = 0.0;
            let mut crown = 0.0;
            for f in &lay.fields {
                let foot = f.low + self.footing.above();
                let top = f.base + self.footing.above() + w.height() - w.plate[2];
                let l = match self.run(&lay, f, 0.0, 0.0) {
                    FenceShape::Run { ends, .. } => ends[0][0].distance(ends[1][0]),
                    _ => long(f),
                };
                face += l * (top - foot);
                crown += l;
            }
            let pieces = |a: f64, one: f64| (a / one - 1e-6).ceil().max(0.0) as usize;
            let block = format!(
                "{} {} × {} × {} mm",
                tr("Fence block"),
                mm(bl),
                mm(bw),
                mm(bh)
            );
            add(block, pieces(face, bl * bh), 0.0, face, face * bw);
            if w.plate[2] > 0.0 {
                let [l, b, t] = w.plate;
                let label = format!(
                    "{} {} × {} × {} mm",
                    tr("Coping plate"),
                    mm(l),
                    mm(b),
                    mm(t)
                );
                add(label, pieces(crown, l), crown, crown * b, crown * b * t);
            }
            if self.pillars() {
                let [l, b, t] = w.pillar_plate;
                let (mut blocks, mut plates, mut volume) = (0, 0, 0.0);
                for p in &lay.posts {
                    let courses = ((p.top - t - p.foot) / bh).round().max(0.0);
                    let each = (p.along * p.across / (bl * bw)).round().max(1.0);
                    blocks += (courses * each) as usize;
                    volume += courses * bh * p.along * p.across;
                    plates += (p.across / b).ceil() as usize;
                }
                let block = format!(
                    "{} {} × {} × {} mm",
                    tr("Pillar block"),
                    mm(bl),
                    mm(bw),
                    mm(bh)
                );
                add(block, blocks, 0.0, 0.0, volume);
                if t > 0.0 {
                    let n = plates as f64;
                    let label = format!(
                        "{} {} × {} × {} mm",
                        tr("Pillar plate"),
                        mm(l),
                        mm(b),
                        mm(t)
                    );
                    add(label, plates, 0.0, n * l * b, n * l * b * t);
                }
            }
        }
        if self.board[0] > 0.0 {
            let label = format!(
                "{} {} × {} mm",
                tr("Concrete board under the fence"),
                mm(self.board[0]),
                mm(self.board[1])
            );
            for f in &lay.fields {
                let l = long(f);
                let a = l * self.board[0];
                add(label.clone(), 1, l, a, a * self.board[1]);
            }
        }
        for f in &lay.fields {
            let l = long(f);
            let z0 = self.infill_foot(f);
            let h = f.top - z0;
            if h < 0.02 || l < 0.01 {
                continue;
            }
            match self.infill {
                FenceInfill::None => {}
                FenceInfill::Slabs { height, thickness } => {
                    let l = l + 2.0 * self.posts.groove;
                    for (lo, hi) in stacked(h, height, 0.0) {
                        let label = format!(
                            "{} {} × {} mm",
                            tr("Concrete fence slab"),
                            mm(hi - lo),
                            mm(thickness)
                        );
                        let a = l * (hi - lo);
                        add(label, 1, l, a, a * thickness);
                    }
                }
                FenceInfill::Panels {
                    mesh,
                    upright,
                    level,
                    twin,
                } => {
                    let label = format!(
                        "{} {} {} mm, {} {} × {}, {} {}",
                        tr(self.infill.label()),
                        tr("h."),
                        mm(h),
                        tr("mesh openings"),
                        mm(mesh[0]),
                        mm(mesh[1]),
                        tr("wires"),
                        if twin {
                            format!("{0}/{1}/{0}", tenth(level), tenth(upright))
                        } else {
                            tenth(level)
                        }
                    );
                    add(label, 1, l, l * h, 0.0);
                }
                FenceInfill::ChainLink { mesh, wire } => {
                    let label = format!(
                        "{} {} {} mm, {} {} × {}, {} {}",
                        tr("Chain-link mesh"),
                        tr("h."),
                        mm(h),
                        tr("mesh openings"),
                        mm(mesh),
                        mm(mesh),
                        tr("wires"),
                        tenth(wire)
                    );
                    add(label, 1, l, l * h, 0.0);
                }
                FenceInfill::Boards {
                    width,
                    thickness,
                    gap,
                } => {
                    let l = l + 2.0 * self.posts.groove;
                    let rows = stacked(h, width, gap);
                    let label =
                        format!("{} {} × {} mm", tr("Fence board"), mm(width), mm(thickness));
                    let n = rows.len();
                    let a: f64 = rows.iter().map(|(lo, hi)| (hi - lo) * l).sum();
                    add(label, n, l * n as f64, a, a * thickness);
                }
                FenceInfill::Pickets {
                    width,
                    thickness,
                    gap,
                } => {
                    let n = spread(l, width, gap).len();
                    let label = format!(
                        "{} {} × {} mm, {} {} mm",
                        tr("Upright fence board"),
                        mm(width),
                        mm(thickness),
                        tr("l."),
                        mm(h)
                    );
                    let a = n as f64 * width * h;
                    add(label, n, n as f64 * h, a, a * thickness);
                    let k = rails(h).len();
                    let rail = format!("{} {} × {} mm", tr("Fence rail"), mm(RAIL.0), mm(RAIL.1));
                    add(rail, k, l * k as f64, 0.0, 0.0);
                }
            }
        }
        for g in &lay.gates {
            let own = &self.gates[g.gate];
            let mut label = format!(
                "{} {} × {} mm, {}",
                tr(own.kind.label()),
                mm(own.width),
                mm(g.top - g.ground),
                tr(match self.gate_infill(own) {
                    GateInfill::AsFence => self.infill.label(),
                    i => i.label(),
                })
            );
            if own.motor {
                label = format!("{label}, {}", tr("motor-driven"));
            }
            add(label, 1, 0.0, own.width * (g.top - g.ground), 0.0);
        }
        // the footing's concrete, less nothing for the posts in it
        let volume: f64 = self
            .pieces_of(&FenceLayout {
                gates: vec![],
                ..lay.clone()
            })
            .iter()
            .filter(|p| p.part == FencePart::Footing)
            .filter_map(|p| match (&p.shape, self.footing) {
                // a strip's end pieces lie in its runs
                (FenceShape::Prism { .. }, FenceFooting::Strip { .. }) => None,
                (FenceShape::Prism { ring, z }, _) => {
                    Some(crate::polygon::signed_area2(ring).abs() / 2.0 * (z.1 - z.0))
                }
                (FenceShape::Run { ends, z, .. }, _) => {
                    let ring = [ends[0][0], ends[0][1], ends[1][1], ends[1][0]];
                    Some(crate::polygon::signed_area2(&ring).abs() / 2.0 * (z.1 - z.0))
                }
                _ => None,
            })
            .sum::<f64>()
            + self.strip_under_posts(&lay);
        if volume > 1e-6 {
            add(tr("Concrete of the fence's footing"), 1, 0.0, 0.0, volume);
        }
        out
    }

    /// A strip's runs end at the pillars' faces: what lies under them.
    fn strip_under_posts(&self, lay: &FenceLayout) -> f64 {
        let FenceFooting::Strip {
            width,
            depth,
            above,
        } = self.footing
        else {
            return 0.0;
        };
        lay.posts
            .iter()
            .filter(|p| p.kind == PostKind::Pillar || p.gate)
            .map(|p| {
                let side = width.max(p.along);
                side * side.max(p.across) * (depth + above)
            })
            .sum()
    }

    /// Where a field's infill starts.
    fn infill_foot(&self, f: &FenceField) -> f64 {
        let wall = self.wall.map_or(0.0, |w| self.footing.above() + w.height());
        f.base + wall + self.board[0] + self.clear
    }

    /// What is off about it, to say by it.
    pub fn problems(&self, model: &Model) -> Vec<&'static str> {
        let lay = self.layout(model);
        let mut out = vec![];
        if lay.adrift {
            out.push("There is no terrain under some of it: it stands at its own height there.");
        }
        if lay.unplaced > 0 {
            out.push("A gate has no room in its piece of the fence and is left out.");
        }
        if let (FenceInfill::Slabs { height, .. }, Some(f)) = (self.infill, lay.fields.first()) {
            let n = (f.top - self.infill_foot(f)) / height;
            if (n - n.round()).abs() * height > 0.005 {
                out.push("The height is no multiple of the slab's: the top slab is cut.");
            }
        }
        if self.infill != FenceInfill::None
            && lay
                .fields
                .first()
                .is_some_and(|f| f.top - self.infill_foot(f) < 0.1)
        {
            out.push("The low wall leaves no room for the infill: raise the fence.");
        }
        out
    }

    /// From its lowest to its highest.
    pub fn span(&self, model: &Model) -> (f64, f64) {
        let lay = self.layout(model);
        let depth = self.footing.depth();
        lay.posts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p.foot).min(p.ground - depth), hi.max(p.top))
        })
    }

    /// Where on the fence `p` is nearest, and how far it is.
    pub fn on_path(&self, p: DVec2) -> Option<(DVec2, f64)> {
        self.path()
            .pieces()
            .into_iter()
            .map(|(a, b, k)| {
                let c = Curve::arc(a, b, k);
                let (t, d) = nearest(&c, p);
                (c.at(t), d)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Put a point between point `i` and the next one.
    pub fn insert_point(&mut self, i: usize, p: DVec2) {
        let mut w = self.as_retaining();
        w.insert_point(i, p);
        (self.points, self.bulges) = (w.points, w.bulges);
    }

    pub fn remove_point(&mut self, i: usize) {
        let mut w = self.as_retaining();
        w.remove_point(i);
        (self.points, self.bulges) = (w.points, w.bulges);
    }

    /// Its path edited as a retaining wall's is.
    fn as_retaining(&self) -> crate::retaining::RetainingWall {
        let mut w = crate::retaining::RetainingWall::new(self.level, self.path());
        w.bulges.resize(self.path().pieces().len(), 0.0);
        w
    }

    /// Turn it the way a mirror does: its sides and arcs change over.
    pub fn mirror(&mut self) {
        self.bulges.iter_mut().for_each(|k| *k = -*k);
        for g in &mut self.gates {
            g.right = !g.right;
        }
    }

    fn gripped(&self, model: &Model) -> Vec<(Grip, FenceGrip)> {
        let lay = self.layout(model);
        let Some(first) = lay.posts.first() else {
            return vec![];
        };
        // at the top of the post nearest to it
        let top = |p: DVec2| {
            lay.posts
                .iter()
                .min_by(|a, b| a.at.distance(p).total_cmp(&b.at.distance(p)))
                .map_or(first.top, |q| q.top)
        };
        let grip = |at: DVec3, how, what| (Grip { at, how }, what);
        let mut out: Vec<_> = self
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| grip(p.extend(top(*p)), GripMove::Flat, FenceGrip::Point(i)))
            .collect();
        for (i, (a, b, k)) in self.path().pieces().into_iter().enumerate() {
            let m = Curve::arc(a, b, k).at(0.5);
            out.push(grip(m.extend(top(m)), GripMove::Flat, FenceGrip::Middle(i)));
        }
        for g in &lay.gates {
            let m = (g.a + g.b) / 2.0;
            out.push(grip(
                m.extend(g.top),
                GripMove::Flat,
                FenceGrip::Gate(g.gate),
            ));
        }
        // beside the first post, clear of the point's own grip
        let side = first.at - first.dir.perp() * (first.across / 2.0 + 0.15);
        out.push(grip(
            side.extend(first.top),
            GripMove::Vertical,
            FenceGrip::Height,
        ));
        out
    }

    /// Its path's points, the middles of its pieces, its gates and its
    /// height.
    pub fn grips(&self, model: &Model) -> Vec<Grip> {
        self.gripped(model).into_iter().map(|(g, _)| g).collect()
    }

    /// Drag grip `i` by `d` to `now`.
    pub fn drag(
        &mut self,
        model: &Model,
        i: usize,
        d: DVec3,
        now: DVec2,
        step: f64,
    ) -> Result<(), String> {
        let (_, what) = *self.gripped(model).get(i).ok_or("no such handle")?;
        match what {
            FenceGrip::Point(i) => self.points[i] = now,
            FenceGrip::Middle(i) => {
                let mut w = self.as_retaining();
                w.bend(i, now);
                self.bulges = w.bulges;
            }
            FenceGrip::Gate(i) => {
                self.gates[i].at = self.on_path(now).map_or(now, |p| p.0);
            }
            FenceGrip::Height => {
                let fine = step / 5.0;
                let h = self.top() + d.z;
                self.set_top(if fine > 0.0 {
                    (h / fine).round() * fine
                } else {
                    h
                });
            }
        }
        Ok(())
    }
}

/// Rows `one` high with `gap` between them, up to `h`: the last cut to fit
/// where a third of it or more is left.
fn stacked(h: f64, one: f64, gap: f64) -> Vec<(f64, f64)> {
    let mut out = vec![];
    let mut z = 0.0;
    while z < h - 1e-6 && out.len() < 500 {
        let top = (z + one).min(h);
        // concrete slabs, close on one another, fill what is left
        let least = if gap > 0.0 { one / 3.0 } else { 0.005 };
        if top - z >= least {
            out.push((z, top));
        }
        z += one + gap;
    }
    out
}

/// Boards `one` wide over `len`, spread evenly with `gap` or a little more
/// between them and half of it at the ends.
fn spread(len: f64, one: f64, gap: f64) -> Vec<(f64, f64)> {
    let n = ((len / (one + gap)) + 1e-6).floor() as usize;
    let pitch = len / n.max(1) as f64;
    (0..n)
        .map(|i| {
            let m = pitch * (i as f64 + 0.5);
            (m - one / 2.0, m + one / 2.0)
        })
        .collect()
}

/// The heights of the rails under upright boards `h` high.
fn rails(h: f64) -> Vec<f64> {
    let end = RAIL_END.min(h / 4.0);
    let n = (((h - 2.0 * end) / RAIL_APART) - 1e-6).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| end + (h - 2.0 * end) * i as f64 / n as f64)
        .collect()
}

/// The wires of a panel or of chain-link mesh over a rectangle.
fn mesh(
    fill: &FenceInfill,
    (x0, x1): (f64, f64),
    (z0, z1): (f64, f64),
    at: &dyn Fn(f64, f64, f64) -> DVec3,
    part: FencePart,
    out: &mut Vec<FencePiece>,
) {
    let mut wire = |a: DVec3, b: DVec3, d: f64| {
        out.push(FencePiece {
            part,
            shape: FenceShape::Wire { a, b, d },
        });
    };
    let (w, h) = (x1 - x0, z1 - z0);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    match *fill {
        FenceInfill::Panels {
            mesh: [mx, mz],
            upright,
            level,
            twin,
        } => {
            // from its middle to both ends
            let n = (w / 2.0 / mx).floor() as i64;
            for i in -n..=n {
                let x = (x0 + x1) / 2.0 + i as f64 * mx;
                wire(at(x, 0.0, z0), at(x, 0.0, z1), upright);
            }
            let y = (upright + level) / 2.0;
            let ys: &[f64] = if twin { &[-y, y] } else { &[y] };
            // the uprights pass the last level wire by 30 mm at the top
            let top = (h - 0.03).max(0.0);
            let k = (top / mz + 1e-6).floor() as usize;
            for i in 0..=k {
                let z = z0 + top - (k - i) as f64 * mz;
                for y in ys {
                    wire(at(x0, *y, z), at(x1, *y, z), level);
                }
            }
        }
        FenceInfill::ChainLink { mesh, wire: d } => {
            // square openings on their corners
            let step = mesh * std::f64::consts::SQRT_2;
            let n = ((w + h) / step).floor() as usize;
            for i in 1..=n {
                let s = i as f64 * step;
                // x + z = s, cut to the rectangle
                let (xa, xb) = ((s - h).max(0.0), s.min(w));
                if xb - xa < 1e-3 {
                    continue;
                }
                wire(
                    at(x0 + xa, 0.0, z0 + s - xa),
                    at(x0 + xb, 0.0, z0 + s - xb),
                    d,
                );
                wire(
                    at(x1 - xa, 0.0, z0 + s - xa),
                    at(x1 - xb, 0.0, z0 + s - xb),
                    d,
                );
            }
            // three tension wires, stouter than the mesh
            for z in [z0, (z0 + z1) / 2.0, z1] {
                wire(at(x0, 0.0, z), at(x1, 0.0, z), d * 1.4);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Level, Transaction};

    fn p(x: f64, y: f64) -> DVec2 {
        DVec2::new(x, y)
    }

    fn fence(key: &str, pts: &[DVec2]) -> (Model, Fence) {
        let mut m = Model::new();
        let e = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let mut f = Fence::new(
            e.id,
            DrawnPath::open(pts.to_vec(), vec![0.0; pts.len() - 1]),
        );
        KINDS.iter().find(|k| k.key == key).unwrap().apply(&mut f);
        Transaction::new("l").insert(e).apply(&mut m).unwrap();
        (m, f)
    }

    #[test]
    fn every_kind_is_whole_and_known_again() {
        for k in &KINDS {
            let (m, mut f) = fence(k.key, &[p(0.0, 0.0), p(12.0, 0.0), p(12.0, 7.0)]);
            f.gates.push(Gate::new(p(5.0, 0.3), GateKind::Double));
            assert!(f.validate().is_ok(), "{}", k.key);
            assert!(f.problems(&m).is_empty(), "{}: {:?}", k.key, f.problems(&m));
            assert_eq!(f.kind().map(|x| x.key), Some(k.key));
            assert!(!f.bill(&m).is_empty());
            let back: Fence = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
            assert_eq!(back, f);
        }
    }

    #[test]
    fn posts_stand_whole_fields_apart_and_the_last_is_cut() {
        let (m, f) = fence("slabs", &[p(0.0, 0.0), p(10.0, 0.0)]);
        let lay = f.layout(&m);
        let xs: Vec<f64> = lay.posts.iter().map(|q| q.at.x).collect();
        for (a, b) in xs.iter().zip([0.0, 1.9, 3.8, 5.7, 7.6, 9.5, 10.0]) {
            assert!((a - b).abs() < 1e-9, "{xs:?}");
        }
        // four slabs in every field, slid 25 mm into the posts: 1850 long
        let bill = f.bill(&m);
        let slab = bill.iter().find(|i| i.label.contains("slab")).unwrap();
        assert_eq!(slab.count, 6 * 4);
        let whole = lay.fields[0].a.distance(lay.fields[0].b) + 2.0 * f.posts.groove;
        assert!((whole - 1.85).abs() < 1e-9);
        // a post 2720 long, 2100 of it over the ground
        let q = &lay.posts[0];
        assert!((q.top - 2.1).abs() < 1e-9 && (q.top - q.foot - 2.72).abs() < 1e-9);
        assert_eq!(divide(2.0, 1.9, false), vec![1.0, 1.0]);
        assert_eq!(divide(5.0, 2.5, false), vec![2.5, 2.5]);
        assert_eq!(divide(6.0, 2.5, true), vec![2.0; 3]);
    }

    #[test]
    fn a_gate_keeps_its_passage_and_its_place() {
        let (m, mut f) = fence("panel-3d", &[p(0.0, 0.0), p(20.0, 0.0)]);
        f.gates.push(Gate::new(p(8.0, 1.0), GateKind::Cantilever));
        f.gates.push(Gate::new(p(10.4, 1.0), GateKind::Wicket));
        let lay = f.layout(&m);
        assert_eq!(lay.unplaced, 0);
        assert!((lay.gates[0].width() - 4.0).abs() < 1e-9);
        assert!((lay.gates[1].width() - 1.0).abs() < 1e-9);
        // side by side they share a post
        assert_eq!(lay.gates[0].posts[1], lay.gates[1].posts[0]);
        // no post stands in a passage
        for g in &lay.gates {
            assert!(lay
                .posts
                .iter()
                .all(|q| q.at.x <= g.a.x + 1e-9 || q.at.x >= g.b.x - 1e-9));
        }
        // moved past the end it stays on the fence, by its end post
        f.gates[0].at = p(30.0, 0.0);
        let lay = f.layout(&m);
        let g = lay.gates.iter().find(|g| g.gate == 0).unwrap();
        assert!((lay.posts[g.posts[1]].at.x - 20.0).abs() < 1e-9);
        // too wide for it, it is left out and said so
        f.gates[0].width = 25.0;
        assert_eq!(f.layout(&m).unplaced, 1);
        assert!(!f.problems(&m).is_empty());
    }

    #[test]
    fn a_block_wall_counts_its_blocks() {
        // pillars 3.6 m apart: 3.2 m clear, eight blocks to a course
        let (m, f) = fence("blocks", &[p(0.0, 0.0), p(7.2, 0.0)]);
        assert!((f.top() - (0.05 + 9.0 * 0.2 + 0.05)).abs() < 1e-9);
        let bill = f.bill(&m);
        let n = |s: &str| bill.iter().find(|i| i.label.starts_with(s)).unwrap().count;
        assert_eq!(n("Fence block"), 2 * 8 * 9);
        assert_eq!(n("Coping plate"), 2 * 8);
        // a pillar 100 mm or more higher: ten courses of two
        assert_eq!(n("Pillar block"), 3 * 10 * 2);
        assert_eq!(n("Pillar plate"), 3 * 2);
        let mut g = f.clone();
        g.set_top(1.12);
        assert_eq!(g.wall.unwrap().courses, 5);
    }

    #[test]
    fn a_closed_fence_shares_its_first_post_and_mitres_its_wall() {
        let (m, mut f) = fence(
            "low-wall-mesh",
            &[p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0), p(0.0, 5.0)],
        );
        f.closed = true;
        let lay = f.layout(&m);
        assert_eq!((lay.posts.len(), lay.fields.len()), (8, 8));
        let volume: f64 = f
            .pieces(&m)
            .iter()
            .filter(|q| q.part == FencePart::Blocks)
            .map(|q| match &q.shape {
                FenceShape::Run { ends, open, z } => {
                    assert_eq!(*open, [false; 2]);
                    let r = [ends[0][0], ends[0][1], ends[1][1], ends[1][0]];
                    crate::polygon::signed_area2(&r).abs() / 2.0 * (z.1 - z.0)
                }
                s => panic!("{s:?}"),
            })
            .sum();
        // a square ring of the wall's middle line, no corner twice
        assert!((volume - 20.0 * 0.2 * 0.4).abs() < 1e-9, "{volume}");
    }

    #[test]
    fn points_gates_and_the_height_are_dragged() {
        let (m, mut f) = fence("panel-2d", &[p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]);
        f.gates.push(Gate::new(p(4.0, 0.0), GateKind::Wicket));
        let n = f.grips(&m).len();
        assert_eq!(n, 3 + 2 + 1 + 1);
        f.drag(&m, 1, DVec3::ZERO, p(12.0, 0.0), 0.05).unwrap();
        assert_eq!(f.points[1], p(12.0, 0.0));
        f.drag(&m, 5, DVec3::ZERO, p(6.0, 2.0), 0.05).unwrap();
        assert!(f.gates[0].at.distance(p(6.0, 0.0)) < 1e-9);
        f.drag(&m, 6, DVec3::Z * 0.2, DVec2::ZERO, 0.05).unwrap();
        assert!((f.height - 2.03).abs() < 1e-9);
        f.insert_point(0, p(5.0, -1.0));
        assert_eq!(f.points.len(), 4);
        f.remove_point(1);
        assert_eq!(f.points.len(), 3);
        assert!(f.validate().is_ok());
    }
}
