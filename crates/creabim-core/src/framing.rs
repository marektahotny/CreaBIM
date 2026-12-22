//! Timber roof framing (drevený krov) and steel members (George
//! 2026-11-26): rafters, purlins, wall plates, posts, collar ties, struts
//! and the rest of a roof's timber, and steel columns, beams (level or
//! sloped) and bracing rods with turnbuckles, drawn as the structural
//! engineer's drawing gives them. Not a structural check: each member
//! keeps what a later calculation needs (its axis, section and its
//! properties, material grade, how its ends are held).
//!
//! A member is a [`crate::Beam`] or a [`crate::Column`] carrying a
//! [`Framing`]; its geometry is the beam's or column's own.

use crate::{Element, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// What a member is in the roof or the frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    /// Krokva.
    #[default]
    Rafter,
    /// Väznica (a middle purlin).
    Purlin,
    /// Vrcholová (hrebeňová) väznica.
    RidgePurlin,
    /// Pomúrnica, on the wall's crown.
    WallPlate,
    /// Stĺpik under a purlin.
    Post,
    /// Kleštiny: a pair of boards clamping the rafters.
    Collar,
    /// Vzpera: a strut from a tie beam or post up to a rafter or purlin.
    Strut,
    /// Pásik: the short knee brace between a post and a purlin.
    KneeBrace,
    /// Väzný trám (a tie beam the posts stand on).
    TieBeam,
    /// Výmena: a trimmer round a chimney or a roof window.
    Trimmer,
    /// Úžlabná krokva: the valley rafter.
    ValleyRafter,
    /// Nárožná krokva: the hip rafter.
    HipRafter,
    /// Námetok: a short rafter extension at the eaves.
    Sprocket,
    /// A steel column.
    SteelColumn,
    /// A steel beam, level or sloped.
    SteelBeam,
    /// A bracing rod (zavetrovacia tyč), with a turnbuckle or not.
    BracingRod,
    /// A prefabricated roof truss (priehradový väzník, George 2026-12-06),
    /// drawn as its bottom chord; see [`crate::truss`].
    Truss,
    /// Stropný trám: a joist of a timber floor or ceiling (George
    /// 2026-12-19), carrying the slab on it; hung on the trámy it butts
    /// into with hangers ([`crate::hanger`]).
    Joist,
    /// A tie rod (tiahlo, George 2026-12-19): a prefabricated tension rod
    /// system, a rod threaded M6–M95 with a fork end connector at each
    /// end pinned to a gusset plate; only pulls. See [`TIE_RODS`].
    TieRod,
}

impl Role {
    /// In the order a structural drawing lists them (George's sample
    /// výkaz reziva 2026-11-26: pomúrnica, stredová väznica, vrcholová
    /// väznica, stĺpik, krokva, kliešťina, výmena, úžlabná krokva).
    pub const TIMBER: [Role; 15] = [
        Role::WallPlate,
        Role::Purlin,
        Role::RidgePurlin,
        Role::Post,
        Role::Rafter,
        Role::Collar,
        Role::Trimmer,
        Role::ValleyRafter,
        Role::HipRafter,
        Role::Strut,
        Role::KneeBrace,
        Role::TieBeam,
        Role::Sprocket,
        Role::Truss,
        Role::Joist,
    ];
    pub const STEEL: [Role; 4] = [
        Role::SteelColumn,
        Role::SteelBeam,
        Role::BracingRod,
        Role::TieRod,
    ];
    /// The timber, then the steel: the menus' order.
    pub const ALL: [Role; 19] = [
        Role::WallPlate,
        Role::Purlin,
        Role::RidgePurlin,
        Role::Post,
        Role::Rafter,
        Role::Collar,
        Role::Trimmer,
        Role::ValleyRafter,
        Role::HipRafter,
        Role::Strut,
        Role::KneeBrace,
        Role::TieBeam,
        Role::Sprocket,
        Role::Truss,
        Role::Joist,
        Role::SteelColumn,
        Role::SteelBeam,
        Role::BracingRod,
        // last: the menus' actions number the roles by their place here
        Role::TieRod,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Role::Rafter => "Rafter",
            Role::Purlin => "Middle purlin",
            Role::RidgePurlin => "Ridge purlin",
            Role::WallPlate => "Wall plate",
            Role::Post => "Post",
            Role::Collar => "Collar tie",
            Role::ValleyRafter => "Valley rafter",
            Role::HipRafter => "Hip rafter",
            Role::Strut => "Strut",
            Role::KneeBrace => "Knee brace",
            Role::TieBeam => "Tie beam",
            Role::Trimmer => "Trimmer",
            Role::Sprocket => "Sprocket",
            Role::SteelColumn => "Steel column",
            Role::SteelBeam => "Steel beam",
            Role::BracingRod => "Bracing rod",
            Role::Truss => "Roof truss",
            Role::Joist => "Floor joist",
            Role::TieRod => "Tie rod",
        }
    }

    /// The key of its icon.
    pub fn icon(self) -> &'static str {
        match self {
            Role::Post | Role::SteelColumn => "column",
            Role::BracingRod | Role::TieRod => "spline",
            _ => "beam",
        }
    }

    /// A rod of the bracing: a bracing rod or a tie rod, only pulling
    /// when the calculation takes rods so.
    pub fn is_rod(self) -> bool {
        matches!(self, Role::BracingRod | Role::TieRod)
    }

    pub fn is_timber(self) -> bool {
        !Role::STEEL.contains(&self)
    }

    /// Is it upright, placed with a click as a column?
    pub fn is_column(self) -> bool {
        matches!(self, Role::Post | Role::SteelColumn)
    }

    /// Drawn in the krov plan as one thin dash-dot line along its axis,
    /// not its outline (George 2026-11-26, as his sample drawing: the
    /// rafters, hip and valley rafters over everything else).
    pub fn schematic(self) -> bool {
        matches!(
            self,
            Role::Rafter | Role::ValleyRafter | Role::HipRafter | Role::Sprocket | Role::Truss
        )
    }

    /// Does it lie on a slope as it is drawn (its angle set in the bar)?
    pub fn slopes(self) -> bool {
        matches!(
            self,
            Role::Rafter
                | Role::ValleyRafter
                | Role::HipRafter
                | Role::Strut
                | Role::KneeBrace
                | Role::Sprocket
                | Role::SteelBeam
                | Role::BracingRod
                | Role::TieRod
        )
    }

    /// The slope a new one starts with, degrees.
    pub fn default_angle(self) -> f64 {
        match self {
            Role::Rafter | Role::Sprocket => 35.0,
            // in plan a valley or hip runs at 45° to the eaves: its slope
            // is set by the roof's (tan α / √2), typed in the bar
            Role::ValleyRafter | Role::HipRafter => 26.0,
            Role::Strut | Role::KneeBrace => 45.0,
            _ => 0.0,
        }
    }

    /// The material grade a new one starts with: timber strength class
    /// C24 (STN EN 338), steel S235 (STN EN 10025-2).
    pub fn default_grade(self) -> &'static str {
        if self.is_timber() {
            "C24"
        } else if self == Role::TieRod {
            "S460"
        } else {
            "S235"
        }
    }

    /// The section a new one starts with.
    pub fn default_section(self) -> &'static str {
        match self {
            Role::Rafter | Role::Sprocket => "KVH 80 × 160",
            Role::Purlin | Role::RidgePurlin | Role::TieBeam => "KVH 140 × 200",
            Role::WallPlate => "KVH 140 × 140",
            Role::Post => "KVH 140 × 140",
            Role::Collar => "KVH 60 × 160",
            Role::Strut | Role::KneeBrace => "KVH 120 × 120",
            Role::Trimmer => "KVH 80 × 160",
            Role::ValleyRafter | Role::HipRafter => "KVH 100 × 240",
            Role::SteelColumn => "HEA 160",
            Role::SteelBeam => "IPE 200",
            Role::BracingRod => "Ø 16",
            Role::TieRod => "M20",
            Role::Truss => "45/120",
            Role::Joist => "KVH 80 × 200",
        }
    }

    /// The letter its position marks start with: D-01, D-02… for the
    /// roof's timber (drevo, as George's sample marks it), O-01… for the
    /// steel.
    pub fn prefix(self) -> &'static str {
        if self == Role::Truss {
            // väzník
            "V"
        } else if self.is_timber() {
            "D"
        } else {
            "O"
        }
    }

    /// How the ends of a new one are held, for a later calculation: a
    /// rod and every timber joint a hinge.
    pub fn default_ends(self) -> [EndFix; 2] {
        [EndFix::Pinned, EndFix::Pinned]
    }
}

/// How an end of a member is held, for a later calculation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndFix {
    /// A hinge: held, free to turn.
    #[default]
    Pinned,
    /// Fixed against turning too.
    Fixed,
    /// Free (a cantilever's end).
    Free,
    /// A steel column's foot as stiff as its base plate and anchors
    /// make it (STN EN 1993-1-8, 6.3.4, 5.2.2.5): rigid, or a spring.
    Base,
}

impl EndFix {
    pub const ALL: [EndFix; 3] = [EndFix::Pinned, EndFix::Fixed, EndFix::Free];
    pub fn label(self) -> &'static str {
        match self {
            EndFix::Pinned => "Pinned",
            EndFix::Fixed => "Fixed",
            EndFix::Free => "Free",
            EndFix::Base => "By base plate",
        }
    }
}

/// How a timber member's end is cut, seen from its side (George
/// 2026-11-27, his sketches of a rafter at the eaves and at the ridge):
/// every cut starts at the end's point on the top edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum EndCut {
    /// Square to the member's axis.
    #[default]
    Square,
    /// Plumb (zvislý rez).
    Plumb,
    /// Plumb down to the height of a square cut's lower corner, then level
    /// in to it (zvislý a vodorovný rez, at the eaves).
    PlumbLevel,
    /// Level (vodorovný rez): a brace butting under a purlin.
    Level,
    /// At this angle from the horizontal, degrees, the lower edge running
    /// on outward (a collar tie cut to the rafter's pitch).
    Angle(f64),
    /// Against the square-cut end and the underside of the member meeting
    /// it at the same point (a rafter at the ridge: one runs through cut
    /// square, the other is fitted to it).
    Fitted,
    /// A lap joint (preplátovanie, spoj na plát) over this length, m (0:
    /// twice the member's depth, 2v as George's sketch has it): the lower
    /// part runs on (`upper` false) or the upper part does; its faces as
    /// `style` says.
    Lap {
        length: f64,
        upper: bool,
        #[serde(default)]
        style: LapStyle,
    },
}

/// The kinds of lap joint (George 2026-11-27, his sketch of five,
/// v the member's depth, the lap 2v long).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LapStyle {
    /// a) Straight: plumb shoulders, the halves meeting level at v/2.
    #[default]
    Straight,
    /// c) Slanted shoulders: each leans out v/4 over the half depth, the
    /// joint v/4 + 2v + v/4 long.
    SlantedShoulders,
    /// d) Oblique: shoulders v/5 deep, the halves meeting on the diagonal
    /// between them.
    Oblique,
    /// e) Sloped: the shoulders 3/5 and 2/5 deep, the halves meeting on
    /// the slope between them.
    Sloped,
}

impl LapStyle {
    pub const ALL: [LapStyle; 4] = [
        LapStyle::Straight,
        LapStyle::SlantedShoulders,
        LapStyle::Oblique,
        LapStyle::Sloped,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LapStyle::Straight => "Straight lap",
            LapStyle::SlantedShoulders => "Lap with slanted shoulders",
            LapStyle::Oblique => "Oblique lap",
            LapStyle::Sloped => "Lap with a sloped seat",
        }
    }

    /// The faces where the two pieces meet, from the top down, as
    /// (along, down): along from the shoulder of the piece whose lower
    /// part runs on, m; down from the top, a share of the depth. `l` the
    /// lap's length, `h` the member's depth. And the joint's whole length.
    pub fn faces(self, l: f64, h: f64) -> (Vec<(f64, f64)>, f64) {
        match self {
            LapStyle::Straight => (vec![(0.0, 0.0), (0.0, 0.5), (l, 0.5), (l, 1.0)], l),
            LapStyle::SlantedShoulders => {
                let q = h / 4.0;
                (
                    vec![(q, 0.0), (0.0, 0.5), (l + 2.0 * q, 0.5), (l + q, 1.0)],
                    l + 2.0 * q,
                )
            }
            LapStyle::Oblique => (vec![(0.0, 0.0), (0.0, 0.2), (l, 0.8), (l, 1.0)], l),
            LapStyle::Sloped => (vec![(0.0, 0.0), (0.0, 0.6), (l, 0.4), (l, 1.0)], l),
        }
    }
}

impl EndCut {
    /// The kinds offered, an angle and a lap with their first values.
    pub const ALL: [EndCut; 7] = [
        EndCut::Square,
        EndCut::Plumb,
        EndCut::PlumbLevel,
        EndCut::Level,
        EndCut::Angle(90.0),
        EndCut::Fitted,
        EndCut::Lap {
            length: 0.0,
            upper: false,
            style: LapStyle::Straight,
        },
    ];

    pub fn label(self) -> &'static str {
        match self {
            EndCut::Square => "Square cut",
            EndCut::Plumb => "Plumb cut",
            EndCut::PlumbLevel => "Plumb and level cut",
            EndCut::Level => "Level cut",
            EndCut::Angle(_) => "Cut at an angle",
            EndCut::Fitted => "Fitted to the member it meets",
            EndCut::Lap { .. } => "Lap joint",
        }
    }

    /// The same kind (an angle or a lap whatever its values).
    pub fn same_kind(self, other: EndCut) -> bool {
        std::mem::discriminant(&self) == std::mem::discriminant(&other)
    }
}

/// What makes a beam or column a member of the roof's timber or of a
/// steel frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Framing {
    pub role: Role,
    /// Its section by name: "KVH 100 × 160", "100/160" (timber, b/h in
    /// mm), "HEA 160", "Ø 16".
    pub section: String,
    /// Strength class or steel grade: "C24", "S235".
    pub grade: String,
    /// How its start and end (a column's foot and head) are held.
    #[serde(default)]
    pub ends: [EndFix; 2],
    /// A bracing rod's turnbuckle (napínák) at its middle.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub turnbuckle: bool,
    /// A tie rod's couplers (spojky) joining its rod's pieces.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub couplers: u8,
    /// A mark typed over the numbered one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    /// How a timber beam's start and end are cut (see [`side_profile`]).
    #[serde(default, skip_serializing_if = "square_ends")]
    pub cuts: [EndCut; 2],
    /// A rafter seated (osedlaná) on the wall plates and purlins it
    /// crosses: notched where its underside runs below their tops.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seat: bool,
    /// A tenon (čap) on the start and the end, its length out from the
    /// cut face, m; 0 none.
    #[serde(default, skip_serializing_if = "no_tenons")]
    pub tenons: [f64; 2],
    /// A collar tie bolted (svorník) to each rafter it clamps: the
    /// thread, mm (12: M12); a washer and a nut each side (George
    /// 2026-11-27).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bolt: Option<u32>,
    /// A prefabricated truss's own data (role [`Role::Truss`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truss: Option<crate::truss::Truss>,
    /// A joist hanger (trámová papuča) at the start and the end, where
    /// the member butts into another (George 2026-12-19).
    #[serde(default, skip_serializing_if = "no_hangers")]
    pub hangers: [Option<crate::hanger::HangerSpec>; 2],
    /// A steel column's base plate and anchor bolts (George 2026-12-21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<crate::baseplate::BasePlate>,
    /// A steel plate drawn under the column's foot (a slab of steel) is
    /// not its base plate, though it looks like one: switched off by hand
    /// (see [`crate::baseplate::foot`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_plate: bool,
}

fn no_hangers(h: &[Option<crate::hanger::HangerSpec>; 2]) -> bool {
    h[0].is_none() && h[1].is_none()
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

fn square_ends(c: &[EndCut; 2]) -> bool {
    c[0] == EndCut::Square && c[1] == EndCut::Square
}

fn no_tenons(t: &[f64; 2]) -> bool {
    t[0] <= 0.0 && t[1] <= 0.0
}

impl Framing {
    pub fn new(role: Role) -> Self {
        Self {
            role,
            section: role.default_section().into(),
            grade: role.default_grade().into(),
            ends: role.default_ends(),
            turnbuckle: role == Role::BracingRod,
            couplers: 0,
            mark: None,
            cuts: [EndCut::Square; 2],
            seat: matches!(role, Role::Rafter | Role::HipRafter | Role::ValleyRafter),
            tenons: [0.0; 2],
            bolt: (role == Role::Collar).then_some(12),
            truss: (role == Role::Truss).then(crate::truss::Truss::default),
            hangers: [None, None],
            base: None,
            no_plate: false,
        }
    }
}

/// The framing of `e`, if it is a member.
pub fn of(e: &Element) -> Option<&Framing> {
    match &e.kind {
        ElementKind::Beam(b) => b.framing.as_ref(),
        ElementKind::Column(c) => c.framing.as_ref(),
        _ => None,
    }
}

// ---------------------------------------------------------------- sections

/// A section's shape family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Sawn or glued timber, b × h.
    Timber,
    /// A rolled I or H (IPE, HEA, HEB).
    I,
    /// A rolled channel (UPN).
    U,
    /// An equal angle.
    L,
    /// A closed square or rectangular hollow section (jäkl), h × b × t.
    Hollow,
    /// A round bar.
    Bar,
}

/// A section with what a calculation needs, in SI units (m, m², m⁴…).
#[derive(Clone, Debug, PartialEq)]
pub struct SectionData {
    pub name: String,
    pub shape: Shape,
    /// Height h and width b.
    pub h: f64,
    pub b: f64,
    /// Web and flange thickness (steel), m.
    pub tw: f64,
    pub tf: f64,
    /// Root radius (rolled steel), m.
    pub r: f64,
    /// Area, m².
    pub area: f64,
    /// Second moments about the strong (y) and weak (z) axis, m⁴.
    pub iy: f64,
    pub iz: f64,
    /// Elastic section moduli, m³.
    pub wy: f64,
    pub wz: f64,
    /// Plastic section moduli (steel), m³.
    pub wply: Option<f64>,
    pub wplz: Option<f64>,
    /// Mass per metre (steel), kg/m; timber is listed by volume.
    pub mass: Option<f64>,
    /// Where the numbers come from.
    pub source: &'static str,
    /// A hollow section hot finished (EN 10210); off: cold formed (EN
    /// 10219), its own buckling curve in STN EN 1993-1-1 tab. 8.3.
    pub hot_finished: bool,
}

impl SectionData {
    /// The perimeter painted, m (painting surface per metre, m²/m),
    /// worked out from the section's dimensions: an I or U section's
    /// faces with the root radii (the toe radii and a UPN's flange slope
    /// left out), an angle's, a hollow section's with its outer corners
    /// rounded to its table's r, else to 2 t (EN 10219-2 for t ≤ 6 mm;
    /// 2,5 t to 10 mm), a round bar's circumference, timber's four sides.
    pub fn paint_perimeter(&self) -> f64 {
        use std::f64::consts::PI;
        let (h, b, tw, r) = (self.h, self.b, self.tw, self.r);
        match self.shape {
            Shape::Timber => 2.0 * (h + b),
            Shape::I => 2.0 * h + 4.0 * b - 2.0 * tw - (8.0 - 2.0 * PI) * r,
            Shape::U => 2.0 * h + 4.0 * b - 2.0 * tw - (4.0 - PI) * r,
            Shape::L => 2.0 * (h + b) - (2.0 - PI / 2.0) * r,
            Shape::Hollow => {
                let ro = if r > 0.0 {
                    r
                } else if tw <= 0.006 + 1e-9 {
                    2.0 * tw
                } else {
                    2.5 * tw
                };
                2.0 * (h + b) - (8.0 - 2.0 * PI) * ro
            }
            Shape::Bar => PI * b,
        }
    }

    /// The section's outline about its centre, x across, y up.
    pub fn outline(&self) -> Vec<DVec2> {
        let (h, b) = (self.h, self.b);
        let (x, y) = (b / 2.0, h / 2.0);
        let p = |v: &[(f64, f64)]| v.iter().map(|&(a, c)| DVec2::new(a, c)).collect::<Vec<_>>();
        match self.shape {
            Shape::Timber => p(&[(-x, -y), (x, -y), (x, y), (-x, y)]),
            Shape::I => {
                let (w, tf) = (self.tw / 2.0, self.tf);
                p(&[
                    (-x, -y),
                    (x, -y),
                    (x, -y + tf),
                    (w, -y + tf),
                    (w, y - tf),
                    (x, y - tf),
                    (x, y),
                    (-x, y),
                    (-x, y - tf),
                    (-w, y - tf),
                    (-w, -y + tf),
                    (-x, -y + tf),
                ])
            }
            Shape::U => {
                // the web on the left, the flanges reaching right
                let (tw, tf) = (self.tw, self.tf);
                p(&[
                    (-x, -y),
                    (x, -y),
                    (x, -y + tf),
                    (-x + tw, -y + tf),
                    (-x + tw, y - tf),
                    (x, y - tf),
                    (x, y),
                    (-x, y),
                ])
            }
            Shape::L => {
                let t = self.tw;
                p(&[
                    (-x, -y),
                    (x, -y),
                    (x, -y + t),
                    (-x + t, -y + t),
                    (-x + t, y),
                    (-x, y),
                ])
            }
            Shape::Hollow => {
                let t = self.tw;
                let outer = p(&[(-x, -y), (x, -y), (x, y), (-x, y)]);
                let inner = p(&[
                    (-x + t, -y + t),
                    (-x + t, y - t),
                    (x - t, y - t),
                    (x - t, -y + t),
                ]);
                crate::profiles::merge(outer, &[inner])
            }
            Shape::Bar => (0..16)
                .map(|i| DVec2::from_angle(std::f64::consts::TAU * i as f64 / 16.0) * (b / 2.0))
                .collect(),
        }
    }
}

/// The density of steel for masses worked out here: 7850 kg/m³ (STN EN
/// 1993-1-1, 3.2.6).
pub const STEEL_DENSITY: f64 = 7850.0;

/// A timber section b × h, its properties worked out.
pub fn timber(name: &str, b: f64, h: f64) -> SectionData {
    SectionData {
        name: name.into(),
        shape: Shape::Timber,
        h,
        b,
        tw: 0.0,
        tf: 0.0,
        r: 0.0,
        area: b * h,
        iy: b * h.powi(3) / 12.0,
        iz: h * b.powi(3) / 12.0,
        wy: b * h * h / 6.0,
        wz: h * b * b / 6.0,
        wply: None,
        wplz: None,
        mass: None,
        source: "b × h",
        hot_finished: false,
    }
}

/// A round steel bar Ø `d`, its properties worked out.
pub fn bar(d: f64) -> SectionData {
    let r = d / 2.0;
    let i = std::f64::consts::PI * r.powi(4) / 4.0;
    let area = std::f64::consts::PI * r * r;
    SectionData {
        name: format!("Ø {:.0}", d * 1000.0),
        shape: Shape::Bar,
        h: d,
        b: d,
        tw: 0.0,
        tf: 0.0,
        r: 0.0,
        area,
        iy: i,
        iz: i,
        wy: i / r,
        wz: i / r,
        // a solid round: d³ / 6
        wply: Some(d.powi(3) / 6.0),
        wplz: Some(d.powi(3) / 6.0),
        mass: Some(area * STEEL_DENSITY),
        source: "Ø, 7850 kg/m³",
        hot_finished: false,
    }
}

/// KVH sections sold by DEKWOOD (dekwood.cz/produkty/kvh), b × h in mm,
/// as the stair stringers already take them.
pub const KVH: [(u32, u32); 10] = [
    (60, 120),
    (60, 140),
    (60, 160),
    (60, 200),
    (60, 240),
    (80, 160),
    (80, 200),
    (80, 240),
    (100, 200),
    (100, 240),
];

/// Sawn structural timber made in the sizes of STN 49 1111 / 49 1212
/// (George's table 2026-12-20, /mnt/project-files/creabim/navrh-prierezu/
/// rezivo-stn-49-1111-tabulky.png): thickness b, mm, and its widths h.
/// Squared timber (hranené) of table 2; planks (fošne, doskové omietané)
/// of table 1 from 45 mm thick – the thinner boards are no beams.
pub const SAWN: [(u32, &[u32]); 11] = [
    (45, &[100, 120, 140, 150, 160, 180, 200, 220, 250]),
    (50, &[100, 120, 140, 150, 160, 180, 200, 220, 250]),
    (60, &[120, 140, 150, 160, 180, 200, 220, 250]),
    (75, &[150, 160, 180, 200, 220, 250]),
    (80, &[80, 100]),
    (100, &[100, 120, 140, 200, 220, 250]),
    (120, &[120, 140, 180]),
    (140, &[140, 160, 200]),
    (160, &[160, 180, 220, 250]),
    (180, &[180]),
    (200, &[200]),
];

/// The sawn sizes of [`SAWN`] as sections "b/h".
pub fn sawn_sections() -> Vec<SectionData> {
    let mut v = vec![];
    for &(b, hs) in SAWN.iter() {
        for &h in hs {
            let mut s = timber(&format!("{b}/{h}"), b as f64 / 1000.0, h as f64 / 1000.0);
            s.source = "STN 49 1111";
            v.push(s);
        }
    }
    v
}

/// The timber sections offered: the sellers' sizes (KVH), then the sawn
/// sizes of the norm.
pub fn timber_sections() -> Vec<SectionData> {
    KVH.iter()
        .map(|&(b, h)| {
            let mut s = timber(
                &format!("KVH {b} × {h}"),
                b as f64 / 1000.0,
                h as f64 / 1000.0,
            );
            s.source = "DEKWOOD KVH";
            s
        })
        .chain(sawn_sections())
        .collect()
}

/// Glued laminated timber (BSH) made to measure (tatranskyprofil.eu,
/// "BSH hranoly na mieru", read 2026-12-20 on George's link): width 60 to
/// 280 mm by 20 mm, height 120 to 1200 mm by 40 mm (lamellas 40 mm
/// thick), GL24/GL28; widths 60 and 80 only in an even number of pieces.
pub fn glulam_sections() -> Vec<SectionData> {
    let mut v = vec![];
    for b in (60..=280).step_by(20) {
        for h in (120..=1200).step_by(40) {
            let mut s = timber(&format!("{b}/{h}"), b as f64 / 1000.0, h as f64 / 1000.0);
            s.source = "BSH na mieru";
            v.push(s);
        }
    }
    v
}

/// The sizes a check may propose for a member of `grade`: glued
/// laminated (GL…) from [`glulam_sections`], solid timber from
/// [`timber_sizes`].
pub fn timber_sizes_for(grade: &str) -> Vec<SectionData> {
    if grade.trim().to_uppercase().starts_with("GL") {
        let mut v = glulam_sections();
        v.sort_by(|a, b| a.area.total_cmp(&b.area).then(b.h.total_cmp(&a.h)));
        v
    } else {
        timber_sizes()
    }
}

/// The timber sizes a statics check may propose for a member that does
/// not pass, the smallest section first (the deeper of equal areas
/// first): only the sellers' sizes of [`timber_sections`], never a size
/// made up (George 2026-11-22, real data).
pub fn timber_sizes() -> Vec<SectionData> {
    // the sawn size first where a KVH is of the same b × h
    let mut v = sawn_sections();
    for k in timber_sections() {
        if !v
            .iter()
            .any(|s| (s.b - k.b).abs() < 1e-6 && (s.h - k.h).abs() < 1e-6)
        {
            v.push(k);
        }
    }
    v.sort_by(|a, b| a.area.total_cmp(&b.area).then(b.h.total_cmp(&a.h)));
    v
}

/// Round bars offered for bracing rods, Ø in mm: the threads the
/// turnbuckles take (see [`TURNBUCKLES`]), and Ø 10 of the steel shelter
/// sample (Kostolanský 10/2023, "R10"), which no TENDITORE takes.
pub const BARS: [u32; 7] = [10, 12, 16, 20, 24, 27, 30];

/// A turnbuckle for a bracing rod.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turnbuckle {
    pub code: &'static str,
    /// The rod's thread, mm.
    pub thread: u32,
    /// The tube's length (A) and outer diameter (C), m.
    pub length: f64,
    pub tube: f64,
    /// How deep a rod goes in at each end (K), m.
    pub insert: f64,
    /// Characteristic tensile resistance Nax,k, kN (for a later check).
    pub nax_k: f64,
}

/// Rothoblaas TENDITORE turnbuckles (DIN 1478, S355 galvanized;
/// rothoblaas.com TENDITORE-sk.pdf): code, thread, A, C, K mm, Nax,k kN.
/// M27 the maker marks as not to DIN 1478.
pub const TURNBUCKLES: [Turnbuckle; 6] = [
    tb("SSS12125", 12, 125.0, 25.0, 35.0, 66.20),
    tb("SSS16170", 16, 170.0, 30.0, 45.0, 97.38),
    tb("SSS20200", 20, 200.0, 33.7, 55.0, 119.09),
    tb("SSS24255", 24, 255.0, 42.4, 70.0, 184.69),
    tb("SSS27255", 27, 255.0, 42.4, 85.0, 184.69),
    tb("SSS30255", 30, 255.0, 51.0, 85.0, 245.92),
];

const fn tb(code: &'static str, thread: u32, a: f64, c: f64, k: f64, n: f64) -> Turnbuckle {
    Turnbuckle {
        code,
        thread,
        length: a / 1000.0,
        tube: c / 1000.0,
        insert: k / 1000.0,
        nax_k: n,
    }
}

/// The turnbuckle a rod Ø `d` (m) takes.
pub fn turnbuckle_for(d: f64) -> Option<Turnbuckle> {
    let mm = (d * 1000.0).round() as u32;
    TURNBUCKLES.iter().copied().find(|t| t.thread == mm)
}

// ---------------------------------------------------------------- tie rods

/// One size of the prefabricated tension rod system (tiahlo) a tie rod
/// is: its rod, fork end connector, the gusset plate it needs and its
/// coupler, mm, and the design tension resistance of the whole system,
/// kN. From the European Technical Assessment ETA-05/0207 of 10 September
/// 2024 (DIBt, EAD 200032-00-0602; /mnt/project-files/creabim/tiahla/):
/// Annex B3 (fork end, gusset plate), B4 (rod), B5 (coupler), B11
/// (Ft,Rd with γM0 1,00 and γM2 1,25 as STN EN 1993-1-1:2024 tab. 8.1
/// and 1993-1-8 recommend). The maker is the data's source only: it is
/// never written in an output (George 2026-12-15).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TieRodSize {
    /// The thread, M6…M95.
    pub thread: u32,
    /// The rod's nominal Ø ds, a rolled thread's reduced Ø dr and the
    /// length o threaded at each end (B4).
    pub ds: f64,
    pub dr: f64,
    pub o: f64,
    /// The fork end: its length from the pin's centre LDT, its outer Ø
    /// dA, its width over the fork IB, the pin's Ø d1, its thread
    /// engagement om and adjustment ± oj (B3).
    pub ldt: f64,
    pub da: f64,
    pub ib: f64,
    pub pin: f64,
    pub om: f64,
    pub oj: f64,
    /// The gusset plate's least thickness b, width round the pin q (S355
    /// plate; S235 only to M12, its own q235) and edge past the pin r (B3).
    pub plate_t: f64,
    pub q355: f64,
    pub q235: Option<f64>,
    pub r: f64,
    /// A coupler's length LM and least outer Ø for ≥ S355 (B5).
    pub coupler_l: f64,
    pub coupler_d: f64,
    /// Ft,Rd of the system for the rod's grade S520, S470, S460, S355
    /// (B11); None where the ETA gives no rod of that grade.
    pub ft_rd: [Option<f64>; 4],
}

/// The rod grades of a tie rod, in the order of [`TieRodSize::ft_rd`]
/// (ETA-05/0207 Annex B2: S520, S470 from M16, S460 all, S355J2 to M12).
pub const TIE_GRADES: [&str; 4] = ["S520", "S470", "S460", "S355"];

impl TieRodSize {
    /// "M20".
    pub fn name(&self) -> String {
        format!("M{}", self.thread)
    }
    /// Ft,Rd of the system for the rod's grade, kN.
    pub fn resistance(&self, grade: &str) -> Option<f64> {
        let g: String = grade.trim().chars().take(4).collect();
        let i = TIE_GRADES.iter().position(|x| *x == g)?;
        self.ft_rd[i]
    }
    /// The grades the ETA gives this size's rod in.
    pub fn grades(&self) -> Vec<&'static str> {
        TIE_GRADES
            .iter()
            .zip(self.ft_rd)
            .filter(|(_, r)| r.is_some())
            .map(|(g, _)| *g)
            .collect()
    }
    /// The rod's length, m, of a system `system` m long from pin to pin:
    /// less a fork end's length each end, plus its thread engagement in
    /// each (B3, the adjustment at its middle).
    pub fn rod_length(&self, system: f64) -> f64 {
        (system - 2.0 * (self.ldt - self.om) / 1000.0).max(0.0)
    }
    /// The shortest system from pin to pin, m: each fork end screwed in
    /// to the end of its adjustment, om + oj (B3), and every piece of
    /// rod at least its two threaded ends 2 o long (B4); `couplers`
    /// couplers more pieces, the rods meeting in each coupler's middle.
    pub fn min_length(&self, couplers: u8) -> f64 {
        let pieces = couplers as f64 + 1.0;
        (2.0 * (self.ldt - self.om - self.oj) + pieces * 2.0 * self.o) / 1000.0
    }
}

#[allow(clippy::too_many_arguments)]
const fn trs(
    thread: u32,
    ds: f64,
    dr: f64,
    o: f64,
    (ldt, da, ib, pin, om, oj): (f64, f64, f64, f64, f64, f64),
    (plate_t, q355, q235, r): (f64, f64, f64, f64),
    (coupler_l, coupler_d): (f64, f64),
    ft_rd: [f64; 4],
) -> TieRodSize {
    const fn opt(v: f64) -> Option<f64> {
        if v > 0.0 {
            Some(v)
        } else {
            None
        }
    }
    TieRodSize {
        thread,
        ds,
        dr,
        o,
        ldt,
        da,
        ib,
        pin,
        om,
        oj,
        plate_t,
        q355,
        q235: opt(q235),
        r,
        coupler_l,
        coupler_d,
        ft_rd: [opt(ft_rd[0]), opt(ft_rd[1]), opt(ft_rd[2]), opt(ft_rd[3])],
    }
}

/// ETA-05/0207 (2024) sizes M6–M95: thread, ds, dr, o; (LDT, dA, IB, pin Ø
/// d1, om, oj); (gusset b, q355, q235 or 0, r); (coupler LM, min dM ≥
/// S355); Ft,Rd kN S520, S470, S460, S355 (0: not given).
pub const TIE_RODS: [TieRodSize; 19] = [
    trs(
        6,
        6.0,
        5.21,
        18.0,
        (42.0, 9.6, 18.0, 6.0, 10.5, 4.5),
        (5.0, 16.7, 18.0, 9.3),
        (34.0, 12.0),
        [0.0, 0.0, 9.05, 7.39],
    ),
    trs(
        8,
        8.0,
        7.04,
        21.0,
        (50.0, 12.6, 22.0, 7.0, 12.5, 4.5),
        (7.0, 21.3, 21.0, 11.8),
        (40.0, 15.0),
        [0.0, 0.0, 16.47, 13.44],
    ),
    trs(
        10,
        10.0,
        8.86,
        25.0,
        (60.0, 15.7, 28.0, 9.0, 15.0, 5.0),
        (8.0, 26.3, 28.0, 14.8),
        (40.0, 20.0),
        [0.0, 0.0, 26.10, 21.30],
    ),
    trs(
        12,
        12.0,
        10.68,
        31.0,
        (73.0, 18.7, 32.0, 11.0, 18.5, 6.5),
        (10.0, 31.4, 33.0, 17.8),
        (50.0, 22.0),
        [0.0, 0.0, 37.92, 30.94],
    ),
    trs(
        16,
        16.0,
        14.50,
        38.0,
        (89.0, 25.0, 44.0, 15.0, 22.5, 7.5),
        (15.0, 41.0, 0.0, 23.8),
        (62.0, 27.0),
        [81.22, 78.96, 70.50, 0.0],
    ),
    trs(
        20,
        20.0,
        18.16,
        45.0,
        (110.0, 31.0, 52.0, 19.0, 27.0, 8.0),
        (18.0, 53.0, 0.0, 29.3),
        (78.0, 35.0),
        [126.9, 123.4, 110.2, 0.0],
    ),
    trs(
        24,
        24.0,
        21.80,
        57.0,
        (133.0, 37.0, 60.0, 23.0, 34.0, 11.0),
        (20.0, 66.0, 0.0, 34.8),
        (94.0, 42.0),
        [182.7, 177.7, 158.6, 0.0],
    ),
    trs(
        27,
        27.0,
        24.80,
        64.0,
        (147.0, 42.0, 65.0, 26.0, 37.5, 12.5),
        (22.0, 77.0, 0.0, 39.3),
        (104.0, 47.0),
        [238.1, 231.5, 206.7, 0.0],
    ),
    trs(
        30,
        30.0,
        27.46,
        70.0,
        (160.0, 46.5, 72.0, 29.0, 42.5, 12.5),
        (25.0, 83.0, 0.0, 43.3),
        (120.0, 52.0),
        [290.6, 282.5, 252.3, 0.0],
    ),
    trs(
        36,
        36.0,
        33.12,
        83.0,
        (192.0, 53.5, 84.0, 33.0, 51.0, 14.0),
        (30.0, 97.0, 0.0, 51.3),
        (140.0, 60.0),
        [423.4, 411.6, 367.5, 0.0],
    ),
    trs(
        42,
        42.0,
        38.78,
        91.0,
        (225.0, 63.0, 97.0, 40.0, 55.0, 15.0),
        (35.0, 117.0, 0.0, 59.8),
        (158.0, 75.0),
        [581.1, 564.9, 504.4, 0.0],
    ),
    trs(
        48,
        48.0,
        44.43,
        104.0,
        (265.0, 74.0, 111.0, 46.0, 62.5, 17.5),
        (40.0, 134.0, 0.0, 70.3),
        (180.0, 85.0),
        [763.7, 742.5, 662.9, 0.0],
    ),
    trs(
        52,
        52.0,
        48.43,
        116.0,
        (285.0, 80.0, 119.0, 48.0, 70.5, 20.0),
        (45.0, 143.0, 0.0, 76.0),
        (195.0, 90.0),
        [911.3, 885.9, 791.0, 0.0],
    ),
    trs(
        56,
        56.0,
        52.09,
        128.0,
        (305.0, 86.0, 130.0, 52.0, 77.5, 22.5),
        (50.0, 152.0, 0.0, 82.5),
        (210.0, 95.0),
        [1052.4, 1023.1, 913.5, 0.0],
    ),
    trs(
        60,
        60.0,
        56.09,
        140.0,
        (335.0, 91.0, 139.0, 56.0, 85.0, 25.0),
        (55.0, 162.0, 0.0, 88.0),
        (245.0, 100.0),
        [1224.5, 1190.5, 1062.9, 0.0],
    ),
    trs(
        64,
        64.0,
        59.74,
        157.0,
        (380.0, 116.0, 157.0, 65.0, 95.0, 30.0),
        (55.0, 185.0, 0.0, 107.0),
        (270.0, 130.0),
        [1387.2, 1348.7, 1204.2, 0.0],
    ),
    trs(
        76,
        76.0,
        71.74,
        192.0,
        (460.0, 134.0, 180.0, 75.0, 115.0, 39.0),
        (65.0, 222.0, 0.0, 129.0),
        (328.0, 150.0),
        [2016.2, 1960.2, 1750.2, 0.0],
    ),
    trs(
        85,
        85.0,
        80.74,
        218.0,
        (520.0, 152.0, 202.0, 85.0, 130.0, 45.0),
        (75.0, 248.0, 0.0, 149.0),
        (370.0, 170.0),
        [2564.9, 2493.7, 2226.5, 0.0],
    ),
    trs(
        95,
        95.0,
        90.72,
        263.0,
        (580.0, 173.0, 229.0, 95.0, 155.0, 60.0),
        (85.0, 281.0, 0.0, 159.0),
        (450.0, 190.0),
        [3252.0, 3161.6, 2822.9, 0.0],
    ),
];

/// A tie rod's size by its section name "M20".
pub fn tie_rod(name: &str) -> Option<TieRodSize> {
    let n: u32 = name.trim().strip_prefix('M')?.trim().parse().ok()?;
    TIE_RODS.iter().copied().find(|t| t.thread == n)
}

/// A bolt's washer (DIN 440 R, for timber) and nut (DIN 934 / ISO 4032),
/// mm: washer hole d1, outside d2, thickness h, mass kg per 1000; nut
/// across flats s, height m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoltParts {
    pub thread: u32,
    pub d1: f64,
    pub d2: f64,
    pub h: f64,
    pub washer_kg_1000: f64,
    pub s: f64,
    pub m: f64,
}

/// DIN 440 R washers (westfieldfasteners.co.uk, Table 1; the same on
/// fasteners.eu) and DIN 934 nuts (Mädler K42 557, the same on norelem
/// 07210), M10 to M24.
pub const BOLT_PARTS: [BoltParts; 5] = [
    bp(10, 11.0, 34.0, 3.0, 19.1, 17.0, 8.0),
    bp(12, 13.5, 44.0, 4.0, 43.3, 19.0, 10.0),
    bp(16, 17.5, 56.0, 5.0, 87.2, 24.0, 13.0),
    bp(20, 22.0, 72.0, 6.0, 174.0, 30.0, 16.0),
    bp(24, 26.0, 85.0, 6.0, 242.0, 36.0, 19.0),
];

const fn bp(thread: u32, d1: f64, d2: f64, h: f64, kg: f64, s: f64, m: f64) -> BoltParts {
    BoltParts {
        thread,
        d1,
        d2,
        h,
        washer_kg_1000: kg,
        s,
        m,
    }
}

pub fn bolt_parts(thread: u32) -> Option<BoltParts> {
    BOLT_PARTS.iter().copied().find(|b| b.thread == thread)
}

/// A bolt through collar ties and the rafter they clamp.
#[derive(Clone, Debug, PartialEq)]
pub struct Bolt {
    /// Its middle, in the rafter's plane, m.
    pub at: DVec3,
    /// Along it, unit, level.
    pub axis: DVec3,
    /// What it holds together, m: the collar ties' and the rafter's
    /// widths.
    pub grip: f64,
    pub thread: u32,
    /// The rafter and the collar ties.
    pub rafter: ElementId,
    pub collars: Vec<ElementId>,
}

impl Bolt {
    /// The threaded rod to order, m: through the grip, a washer and a
    /// nut each side, rounded up to whole centimetres.
    pub fn length(&self) -> f64 {
        let p = bolt_parts(self.thread);
        let ends = p.map_or(0.0, |p| 2.0 * (p.h + p.m) / 1000.0);
        ((self.grip + ends) * 100.0 - 1e-6).ceil() / 100.0
    }
}

/// The least spacings of a bolt in timber, as multiples of its
/// diameter d (Pokrývačské pravidlá CSS 01/2026, časť III, 6.8 (5),
/// p. 91): from a loaded end 7d and at least 80 mm, from a loaded edge
/// 4d.
pub const BOLT_END_D: f64 = 7.0;
pub const BOLT_END_MIN: f64 = 0.08;
pub const BOLT_EDGE_D: f64 = 4.0;

/// A washer under a bolt in timber at least 3d across and 0,3d thick
/// (Pokrývačské pravidlá CSS 01/2026, časť III, 6.8 (2), p. 91).
pub fn washer_fits(p: &BoltParts) -> bool {
    let d = p.thread as f64;
    p.d2 >= 3.0 * d - 1e-9 && p.h >= 0.3 * d - 1e-9
}

/// How far a bolt is from a member it passes through, m: along the
/// member to its nearer end, and square to it to its nearer edge.
pub fn bolt_clearance(model: &Model, bolt: &Bolt, e: &Element) -> Option<(f64, f64)> {
    use glam::DVec2;
    let p = side_profile(model, e)?;
    let q = DVec2::new(
        (bolt.at.truncate() - p.origin.truncate()).dot(p.dir),
        bolt.at.z - p.origin.z,
    );
    let u = DVec2::new(1.0, p.slope).normalize();
    let n = u.perp();
    // the nearest crossing of the outline from q along +-v
    let ray = |v: DVec2| {
        let mut best = f64::INFINITY;
        let k = p.points.len();
        for i in 0..k {
            let (a, b) = (p.points[i], p.points[(i + 1) % k]);
            let e = b - a;
            let den = v.perp_dot(e);
            if den.abs() < 1e-12 {
                continue;
            }
            let t = (a - q).perp_dot(e) / den;
            let s = (a - q).perp_dot(v) / den;
            if t > 1e-9 && (-1e-9..=1.0 + 1e-9).contains(&s) {
                best = best.min(t);
            }
        }
        best
    };
    let end = ray(u).min(ray(-u));
    let edge = ray(n).min(ray(-n));
    (end.is_finite() && edge.is_finite()).then_some((end, edge))
}

/// A roof's laths and counter-laths, as long as they run.
#[derive(Clone, Debug, PartialEq)]
pub struct BattenRun {
    pub roof: ElementId,
    pub battens: crate::Battens,
    /// The laths, m: the slopes' area over their spacing.
    pub laths: f64,
    /// The counter-laths, m: one along each rafter under the roof, as
    /// long as it (George's sample: the rafters' total length).
    pub counter: f64,
}

/// The laths and counter-laths of the roofs that count them.
pub fn batten_runs(model: &Model) -> Vec<BattenRun> {
    let rafters: Vec<(glam::DVec2, f64)> = model
        .iter()
        .filter_map(|e| {
            let f = of(e)?;
            let ElementKind::Beam(b) = &e.kind else {
                return None;
            };
            (f.role == Role::Rafter).then(|| ((b.start + b.end) / 2.0, length(model, e)))
        })
        .collect();
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Roof(r) = &e.kind else {
                return None;
            };
            let b = r.battens.clone()?;
            let laths = if b.spacing > 1e-6 {
                r.slope_area() / b.spacing
            } else {
                0.0
            };
            let eaves = r.eave_outline();
            let counter = if b.counter.is_some() {
                rafters
                    .iter()
                    .filter(|(m, _)| crate::polygon::contains(&eaves, *m))
                    .map(|x| x.1)
                    .sum()
            } else {
                0.0
            };
            Some(BattenRun {
                roof: e.id,
                battens: b,
                laths,
                counter,
            })
        })
        .collect()
}

/// The least gap between timber and a chimney's face (Pokrývačské
/// pravidlá CSS 01/2026, časť XVI, 4.3.8.4, s. 531, after ČSN 73 4201
/// 6.5.5): 50 mm, to be filled with stone wool.
pub const CHIMNEY_GAP: f64 = 0.05;

/// The chimneys: outlines in plan pulled up through a roof, with how
/// high they run, m.
pub fn chimneys(model: &Model) -> Vec<(ElementId, Vec<glam::DVec2>, f64, f64)> {
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Part(p) = &e.kind else {
                return None;
            };
            if p.void {
                return None;
            }
            let o = crate::roofmetal::chimney_outline(model, e.id)?;
            let crate::parts::Form::Extrusion { base, height, .. } = &p.form else {
                return None;
            };
            let z0 = crate::members::elevation(model, p.level) + base;
            let z1 = z0 + height;
            let c = o.iter().copied().sum::<glam::DVec2>() / o.len() as f64;
            let top = crate::roofmetal::roof_top_at(model, c)?;
            (z0 < top && z1 > top).then_some((e.id, o, z0, z1))
        })
        .collect()
}

/// How near a timber member comes to a chimney, m, where it is nearer
/// than [`CHIMNEY_GAP`]: the chimney and the gap in plan between its
/// face and the member, at heights both reach.
pub fn chimney_too_near(model: &Model, e: &Element) -> Option<(ElementId, f64)> {
    use glam::DVec2;
    let f = of(e)?;
    if !f.role.is_timber() {
        return None;
    }
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    let p = side_profile(model, e)?;
    let (lo, hi) = p
        .points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, c), q| {
            (a.min(q.y), c.max(q.y))
        });
    let (z0, z1) = (p.origin.z + lo, p.origin.z + hi);
    let xs = p
        .points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, c), q| {
            (a.min(q.x), c.max(q.x))
        });
    let across = p.dir.perp() * b.width / 2.0;
    let o = p.origin.truncate();
    let (a, c) = (o + p.dir * xs.0, o + p.dir * xs.1);
    let foot = vec![a - across, c - across, c + across, a + across];
    let seg = |q: DVec2, s0: DVec2, s1: DVec2| {
        let d = s1 - s0;
        let t = ((q - s0).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
        q.distance(s0 + d * t)
    };
    let gap = |a: &[DVec2], b: &[DVec2]| {
        if crate::polygon::overlap(a, b) {
            return 0.0;
        }
        let one = |a: &[DVec2], b: &[DVec2]| {
            a.iter()
                .flat_map(|q| (0..b.len()).map(move |i| seg(*q, b[i], b[(i + 1) % b.len()])))
                .fold(f64::INFINITY, f64::min)
        };
        one(a, b).min(one(b, a))
    };
    chimneys(model)
        .into_iter()
        .filter(|(_, _, c0, c1)| *c0 < z1 && *c1 > z0)
        .map(|(id, out, _, _)| (id, gap(&foot, &out)))
        .filter(|(_, d)| *d < CHIMNEY_GAP - 1e-6)
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// The bolts of the collar ties: one where a bolted collar tie clamps a
/// rafter, through it and the tie on its other side when they are a
/// pair (George 2026-11-27).
pub fn bolts(model: &Model) -> Vec<Bolt> {
    use glam::DVec2;
    let mut out: Vec<Bolt> = vec![];
    let collars: Vec<(&Element, SideProfile, u32)> = model
        .iter()
        .filter_map(|e| {
            let f = of(e)?;
            let t = f.bolt?;
            (f.role == Role::Collar).then_some(())?;
            Some((e, side_profile(model, e)?, t))
        })
        .collect();
    if collars.is_empty() {
        return out;
    }
    for r in model.iter() {
        let Some(f) = of(r) else { continue };
        if !matches!(f.role, Role::Rafter | Role::HipRafter | Role::ValleyRafter) {
            continue;
        }
        let Some(rp) = side_profile(model, r) else {
            continue;
        };
        let across = rp.dir.perp();
        let to_frame = |p: &SideProfile, q: DVec2| {
            let w = p.origin + (p.dir * q.x).extend(q.y);
            DVec2::new(
                (w.truncate() - rp.origin.truncate()).dot(rp.dir),
                w.z - rp.origin.z,
            )
        };
        let mut here: Vec<(DVec2, f64, ElementId, f64, u32)> = vec![];
        for (c, cp, t) in &collars {
            if cp.dir.perp_dot(rp.dir).abs() > 0.02 {
                continue;
            }
            let off = (cp.origin.truncate() - rp.origin.truncate()).dot(across);
            if (off.abs() - (cp.width + rp.width) / 2.0).abs() > 0.005 {
                continue;
            }
            let poly: Vec<DVec2> = cp.points.iter().map(|q| to_frame(cp, *q)).collect();
            let Some((centre, area)) = overlap(&rp.points, &poly) else {
                continue;
            };
            if area < 1e-4 {
                continue;
            }
            here.push((centre, off, c.id, cp.width, *t));
        }
        // the ties either side at one place: one bolt through them all
        let mut used = vec![false; here.len()];
        for i in 0..here.len() {
            if used[i] {
                continue;
            }
            used[i] = true;
            let mut group = vec![i];
            for j in i + 1..here.len() {
                if !used[j]
                    && here[j].0.distance(here[i].0) < 0.05
                    && here[j].1.signum() != here[i].1.signum()
                {
                    used[j] = true;
                    group.push(j);
                    break;
                }
            }
            let centre = group.iter().map(|&k| here[k].0).sum::<DVec2>() / group.len() as f64;
            let mid = if group.len() == 2 {
                0.0
            } else {
                // a single tie: the bolt's middle between it and the
                // rafter's far face
                here[i].1.signum() * here[i].3 / 2.0
            };
            let at = rp.origin + (rp.dir * centre.x + across * mid).extend(centre.y);
            out.push(Bolt {
                at,
                axis: across.extend(0.0),
                grip: rp.width + group.iter().map(|&k| here[k].3).sum::<f64>(),
                thread: group.iter().map(|&k| here[k].4).max().unwrap_or(12),
                rafter: r.id,
                collars: group.iter().map(|&k| here[k].2).collect(),
            });
        }
    }
    out
}

/// Where outline `a` and the convex outline `b` overlap: the middle of
/// the overlap and its area.
fn overlap(a: &[glam::DVec2], b: &[glam::DVec2]) -> Option<(glam::DVec2, f64)> {
    use glam::DVec2;
    let area = |p: &[DVec2]| -> f64 {
        (0..p.len())
            .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
            .sum::<f64>()
            / 2.0
    };
    let sign = area(b).signum();
    let mut poly = a.to_vec();
    for i in 0..b.len() {
        let (p, q) = (b[i], b[(i + 1) % b.len()]);
        let inside = |x: DVec2| (q - p).perp_dot(x - p) * sign >= 0.0;
        let mut next = vec![];
        for k in 0..poly.len() {
            let (s, e) = (poly[k], poly[(k + 1) % poly.len()]);
            let (si, ei) = (inside(s), inside(e));
            if si {
                next.push(s);
            }
            if si != ei {
                let d1 = (q - p).perp_dot(s - p);
                let d2 = (q - p).perp_dot(e - p);
                next.push(s + (e - s) * (d1 / (d1 - d2)));
            }
        }
        poly = next;
        if poly.len() < 3 {
            return None;
        }
    }
    let a2 = area(&poly);
    if a2.abs() < 1e-12 {
        return None;
    }
    let mut c = DVec2::ZERO;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        c += (p + q) * p.perp_dot(q);
    }
    Some((c / (6.0 * a2), a2.abs()))
}

/// The steel sections offered.
pub fn steel_sections() -> Vec<SectionData> {
    let mut v = crate::steeltables::rolled();
    v.extend(BARS.iter().map(|d| bar(*d as f64 / 1000.0)));
    v
}

/// A section by name: the catalogues', else a timber "b/h" or "b × h"
/// in mm, else a bar "Ø d".
pub fn section(name: &str) -> Option<SectionData> {
    let name = name.trim();
    if let Some(s) = timber_sections()
        .into_iter()
        .chain(steel_sections())
        .find(|s| s.name == name)
    {
        return Some(s);
    }
    if let Some(t) = tie_rod(name) {
        let mut s = bar(t.ds / 1000.0);
        s.name = t.name();
        s.source = "ETA (EAD 200032-00-0602)";
        return Some(s);
    }
    if let Some(d) = name.strip_prefix("Ø") {
        let d: f64 = d.trim().replace(',', ".").parse().ok()?;
        return (d > 0.0).then(|| bar(d / 1000.0));
    }
    let (b, h) = name
        .split_once('/')
        .or_else(|| name.split_once('×'))
        .or_else(|| name.split_once('x'))?;
    let num = |s: &str| {
        s.trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|v| *v > 0.0)
    };
    let (b, h) = (num(b)?, num(h)?);
    Some(timber(&format!("{b:.0}/{h:.0}"), b / 1000.0, h / 1000.0))
}

/// The label a member's section is written with on a drawing: timber
/// "100/160" (b/h), steel by its name.
pub fn section_label(s: &SectionData) -> String {
    match s.shape {
        Shape::Timber => format!("{:.0}/{:.0}", s.b * 1000.0, s.h * 1000.0),
        _ => s.name.clone(),
    }
}

/// Set `e`'s beam or column to `f`'s section: its width and depth, its
/// outline for a steel one. A section not known is left as it is.
pub fn apply(e: &mut Element, f: Framing) {
    match &mut e.kind {
        ElementKind::Beam(b) => {
            b.framing = Some(f);
            fit_beam(b);
        }
        ElementKind::Column(c) => {
            c.framing = Some(f);
            fit_column(c);
        }
        _ => {}
    }
}

/// A member beam's width, depth and outline from its framing's section.
pub fn fit_beam(b: &mut crate::Beam) {
    let Some(s) = b.framing.as_ref().and_then(|f| section(&f.section)) else {
        return;
    };
    b.width = s.b;
    b.depth = s.h;
    b.section = (s.shape != Shape::Timber).then(|| crate::members::Section {
        name: s.name.clone(),
        points: s.outline(),
    });
}

/// A member column's profile and outline from its framing's section.
pub fn fit_column(c: &mut crate::Column) {
    let Some(s) = c.framing.as_ref().and_then(|f| section(&f.section)) else {
        return;
    };
    c.profile = match s.shape {
        Shape::Bar => crate::members::Profile::Round { diameter: s.b },
        _ => crate::members::Profile::Rectangle {
            width: s.b,
            depth: s.h,
        },
    };
    c.section = (!matches!(s.shape, Shape::Timber | Shape::Bar)).then(|| crate::members::Section {
        name: s.name.clone(),
        points: s.outline(),
    });
}

/// The names of the sections a member of `role` can take.
pub fn section_names(role: Role) -> Vec<String> {
    if role.is_timber() {
        timber_sections().into_iter().map(|s| s.name).collect()
    } else if role == Role::BracingRod {
        BARS.iter().map(|d| format!("Ø {d}")).collect()
    } else if role == Role::TieRod {
        TIE_RODS.iter().map(|t| t.name()).collect()
    } else {
        steel_sections().into_iter().map(|s| s.name).collect()
    }
}

/// A member's axis in 3D (the analytical line a calculation takes): a
/// beam's from its top line down to the section's middle, a column's
/// from foot to head through its position.
pub fn axis(model: &Model, e: &Element) -> Option<(DVec3, DVec3)> {
    match &e.kind {
        ElementKind::Beam(b) => {
            let (a, z) = b.axis(model);
            let up = b.up.unwrap_or(DVec3::Z).normalize_or(DVec3::Z);
            let down = up * (b.depth / 2.0);
            Some((a - down, z - down))
        }
        ElementKind::Column(c) => {
            let (z0, z1) = c.span(model);
            Some((c.position.extend(z0), c.position.extend(z1)))
        }
        _ => None,
    }
}

/// A member's length along its axis, m; a timber beam's cut ends taken
/// in, the longest it runs (the piece to order).
pub fn length(model: &Model, e: &Element) -> f64 {
    if let Some(p) = side_profile(model, e) {
        let d = glam::DVec2::new(1.0, p.slope).normalize();
        let s: Vec<f64> = p
            .points
            .iter()
            .chain(p.tenons.iter().flatten())
            .map(|q| q.dot(d))
            .collect();
        let lo = s.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = s.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        return hi - lo;
    }
    axis(model, e).map_or(0.0, |(a, b)| a.distance(b))
}

/// A timber beam seen from its side: the outline of its cut ends, in the
/// upright plane through its axis.
#[derive(Clone, Debug, PartialEq)]
pub struct SideProfile {
    /// The start of its top line in the model, m.
    pub origin: DVec3,
    /// Its direction in plan, unit.
    pub dir: glam::DVec2,
    /// How much its top rises a metre in plan.
    pub slope: f64,
    /// Its outline: x along `dir` in plan, z up from `origin`, m: the end's
    /// cut from its top point down, then the start's from its bottom up.
    pub points: Vec<glam::DVec2>,
    /// Its width across, m.
    pub width: f64,
    /// Its tenons' outlines in the same frame, a third of its width
    /// thick, in the middle.
    pub tenons: Vec<Vec<glam::DVec2>>,
    /// Where it is seated on a wall plate or purlin.
    pub seats: Vec<Seat>,
}

/// A timber beam's side outline with its ends cut as its framing says;
/// none for steel, a column, a beam lying on a slope sideways (its
/// section not upright) or one without framing.
pub fn side_profile(model: &Model, e: &Element) -> Option<SideProfile> {
    use glam::DVec2;
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    let f = b.framing.as_ref()?;
    if !f.role.is_timber() {
        return None;
    }
    let (a, z) = b.axis(model);
    let run = (z - a).truncate();
    let len = run.length();
    if len < 1e-6 {
        return None;
    }
    let dir = run / len;
    let across = dir.perp().extend(0.0);
    // the section upright in the plane of the axis
    if b.up
        .is_some_and(|u| u.normalize_or(DVec3::Z).dot(across).abs() > 1e-3)
    {
        return None;
    }
    let slope = (z.z - a.z) / len;
    let h = b.depth;
    let hv = h * (1.0 + slope * slope).sqrt();
    let top = |x: f64| slope * x;
    let bottom = |x: f64| slope * x - hv;
    // square to the axis, down
    let down = DVec2::new(slope, -1.0).normalize() * h;
    // where the line from `p` along `d` meets the bottom line
    let to_bottom = |p: DVec2, d: DVec2| -> Option<DVec2> {
        let den = d.y - slope * d.x;
        if den.abs() < 1e-9 {
            return None;
        }
        let t = (bottom(p.x) - p.y) / den;
        (t > 0.0).then(|| p + d * t)
    };
    let cut = |k: usize| -> Vec<DVec2> {
        let tx = if k == 0 { 0.0 } else { len };
        let t = DVec2::new(tx, top(tx));
        let out = if k == 0 { -1.0 } else { 1.0 };
        let plumb = vec![t, DVec2::new(tx, bottom(tx))];
        match f.cuts[k] {
            EndCut::Square => vec![t, t + down],
            EndCut::Plumb => plumb,
            EndCut::PlumbLevel => {
                let sq = t + down;
                // the square cut's lower corner inside the end: plumb to
                // its height, level in to it
                if (sq.x - tx) * out < -1e-6 {
                    vec![t, DVec2::new(tx, sq.y), sq]
                } else {
                    plumb
                }
            }
            EndCut::Level => to_bottom(t, DVec2::new(out, 0.0))
                .or_else(|| to_bottom(t, DVec2::new(-out, 0.0)))
                .map_or(plumb.clone(), |p| vec![t, p]),
            EndCut::Angle(deg) => {
                let r = deg.clamp(5.0, 175.0).to_radians();
                to_bottom(t, DVec2::new(out * r.cos(), -r.sin())).map_or(plumb, |p| vec![t, p])
            }
            EndCut::Lap {
                length,
                upper,
                style,
            } => {
                // 2v unless typed (George's sketch)
                let l = if length > 1e-6 { length } else { 2.0 * h };
                let (faces, whole) = style.faces(l, h);
                if whole > len / 2.0 + 1e-9 {
                    return plumb;
                }
                faces
                    .into_iter()
                    .map(|(along, down)| {
                        // in from this end: the piece whose upper part runs
                        // on is the other piece turned end for end
                        let u = if upper { along } else { whole - along };
                        let x = tx - out * u;
                        DVec2::new(x, top(x) - down * hv)
                    })
                    .collect()
            }
            EndCut::Fitted => fitted(model, e.id, b, k, a, dir, slope, hv, t).unwrap_or(plumb),
        }
    };
    let end = cut(1);
    let start = cut(0);
    // tenons on a cut of one face, out along the member, `l` deep square
    // to the face (George 2026-11-27: a knee brace into its post and
    // purlin)
    let mut tenons = vec![];
    for (k, face) in [(0usize, &start), (1, &end)] {
        let l = f.tenons[k];
        let single = matches!(
            f.cuts[k],
            EndCut::Square | EndCut::Plumb | EndCut::Level | EndCut::Angle(_)
        );
        if l <= 0.0 || !single || face.len() != 2 {
            continue;
        }
        let out = if k == 0 { -1.0 } else { 1.0 };
        let along = DVec2::new(out, out * slope).normalize();
        let (t, q) = (face[0], face[1]);
        let mut n = (q - t).perp().normalize_or_zero();
        if n.dot(along) < 0.0 {
            n = -n;
        }
        let c = along.dot(n);
        if c < 0.2 {
            continue;
        }
        let v = along * (l / c);
        // a hair off the face, so that a section cuts it as a piece of its
        // own and not one outline with the member's
        let g = n * 2e-4;
        let mut p = vec![t + g, t + v, q + v, q + g];
        if k == 0 {
            p.reverse();
        }
        tenons.push(p);
    }
    let ne = end.len();
    let mut points = end;
    points.extend(start.into_iter().rev());
    let mut seats = vec![];
    if f.seat && ne >= 1 && points.len() > ne {
        let (from, to) = (points[ne - 1], points[ne]);
        let notches = supports(model, e.id, a, dir, b.width);
        let under = seat_line(from, to, &notches, slope, hv, &mut seats);
        points.splice(ne..ne, under);
    }
    Some(SideProfile {
        origin: a,
        dir,
        slope,
        points,
        width: b.width,
        tenons,
        seats,
    })
}

/// A rafter's seat (osedlanie) on a wall plate or purlin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub support: ElementId,
    /// How deep the notch reaches into the rafter, square to its axis, m.
    pub depth: f64,
}

/// The wall plates and purlins a member's line crosses in plan, in its
/// side frame: (which, from, to along it, their top up from `origin`).
fn supports(
    model: &Model,
    id: ElementId,
    origin: DVec3,
    dir: glam::DVec2,
    width: f64,
) -> Vec<(ElementId, f64, f64, f64)> {
    let mut out = vec![];
    for o in model.iter() {
        let ElementKind::Beam(ob) = &o.kind else {
            continue;
        };
        if o.id == id {
            continue;
        }
        let Some(of) = &ob.framing else { continue };
        if !matches!(of.role, Role::WallPlate | Role::Purlin | Role::RidgePurlin) {
            continue;
        }
        let (oa, oz) = ob.axis(model);
        let run = (oz - oa).truncate();
        let sl = run.length();
        if sl < 1e-6 {
            continue;
        }
        let sd = run / sl;
        let sin = dir.perp_dot(sd);
        if sin.abs() < 0.2 {
            continue;
        }
        let w = oa.truncate() - origin.truncate();
        let x = w.perp_dot(sd) / sin;
        let s = w.perp_dot(dir) / sin;
        let tol = width / 2.0 / sin.abs() + 1e-6;
        if s < -tol || s > sl + tol {
            continue;
        }
        let half = ob.width / 2.0 / sin.abs();
        let zs = oa.z + (oz.z - oa.z) * s.clamp(0.0, sl) / sl - origin.z;
        out.push((o.id, x - half, x + half, zs));
    }
    out
}

/// The underside from `from` to `to` (both on it) with the material
/// below the supports' tops taken out over their widths; the points
/// between, and each seat's depth into `seats`. A support whose top
/// reaches the member's top is left out (it would cut it through).
fn seat_line(
    from: glam::DVec2,
    to: glam::DVec2,
    notches: &[(ElementId, f64, f64, f64)],
    slope: f64,
    hv: f64,
    seats: &mut Vec<Seat>,
) -> Vec<glam::DVec2> {
    use glam::DVec2;
    let top = |x: f64| slope * x;
    let bottom = |x: f64| slope * x - hv;
    let (lo, hi) = (from.x.min(to.x), from.x.max(to.x));
    let valid: Vec<_> = notches
        .iter()
        .filter(|n| n.3 < top(n.1) - 0.01 && n.3 < top(n.2) - 0.01)
        .filter(|n| n.2 > lo + 1e-6 && n.1 < hi - 1e-6)
        .collect();
    for n in &valid {
        let (a, b) = (n.1.max(lo), n.2.min(hi));
        let d = (n.3 - bottom(a)).max(n.3 - bottom(b));
        if d > 1e-4 {
            seats.push(Seat {
                support: n.0,
                depth: d / (1.0 + slope * slope).sqrt(),
            });
        }
    }
    if seats.is_empty() {
        return vec![];
    }
    // where the line changes: the notches' sides and where the underside
    // meets their tops
    let mut xs = vec![];
    for n in &valid {
        xs.push(n.1);
        xs.push(n.2);
        if slope.abs() > 1e-9 {
            let x = (n.3 + hv) / slope;
            if x > n.1 && x < n.2 {
                xs.push(x);
            }
        }
    }
    xs.retain(|x| *x > lo + 1e-6 && *x < hi - 1e-6);
    let fwd = to.x > from.x;
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if !fwd {
        xs.reverse();
    }
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    // the level over a stretch, at its middle
    let level = |m: f64| {
        valid
            .iter()
            .filter(|n| n.1 < m && m < n.2)
            .map(|n| n.3)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let at = |x: f64, lv: f64| DVec2::new(x, bottom(x).max(lv));
    let mut out: Vec<DVec2> = vec![];
    // up from the end's own corner when it lies under a seat
    let first = xs.first().copied().unwrap_or(to.x);
    let up = at(from.x, level((from.x + first) / 2.0));
    if up.y > from.y + 1e-9 {
        out.push(up);
    }
    let mut prev = from.x;
    for (i, &x) in xs.iter().enumerate() {
        let next = xs.get(i + 1).copied().unwrap_or(to.x);
        let before = at(x, level((prev + x) / 2.0));
        let after = at(x, level((x + next) / 2.0));
        out.push(before);
        if before.distance(after) > 1e-9 {
            out.push(after);
        }
        prev = x;
    }
    let down = at(to.x, level((prev + to.x) / 2.0));
    if down.y > to.y + 1e-9 {
        out.push(down);
    }
    // no point on the plain underside between two others
    let mut all = vec![from];
    all.extend(out);
    all.push(to);
    let mut kept: Vec<DVec2> = vec![all[0]];
    for i in 1..all.len() - 1 {
        let (p, q, r) = (*kept.last().unwrap(), all[i], all[i + 1]);
        if (q - p).perp_dot(r - q).abs() < 1e-9 || q.distance(p) < 1e-9 {
            continue;
        }
        kept.push(q);
    }
    kept[1..].to_vec()
}

/// A rafter's end at the ridge fitted to the rafter meeting it there
/// (square cut, running through): down its cut face, then up under its
/// underside to this one's own. In `this` beam's side frame.
#[allow(clippy::too_many_arguments)]
fn fitted(
    model: &Model,
    id: ElementId,
    this: &crate::Beam,
    k: usize,
    origin: DVec3,
    dir: glam::DVec2,
    slope: f64,
    hv: f64,
    t: glam::DVec2,
) -> Option<Vec<glam::DVec2>> {
    use glam::DVec2;
    let (a, z) = this.axis(model);
    let at = if k == 0 { a } else { z };
    let frame = |p: DVec3| DVec2::new((p.truncate() - origin.truncate()).dot(dir), p.z - origin.z);
    for o in model.iter() {
        let ElementKind::Beam(ob) = &o.kind else {
            continue;
        };
        if o.id == id || ob.framing.is_none() {
            continue;
        }
        let (oa, oz) = ob.axis(model);
        // the other's end at this one's end, in the same upright plane
        let near = if oa.distance(at) < 0.02 {
            oa
        } else if oz.distance(at) < 0.02 {
            oz
        } else {
            continue;
        };
        let far = if near == oa { oz } else { oa };
        let off = (far.truncate() - origin.truncate()).perp_dot(dir).abs();
        if off > 0.02 {
            continue;
        }
        let (p, q) = (frame(near), frame(far));
        let os = (q.y - p.y) / (q.x - p.x);
        if !os.is_finite() || (os - slope).abs() < 1e-6 {
            continue;
        }
        let ohv = ob.depth * (1.0 + os * os).sqrt();
        // the other's square face, from the shared top point down to its
        // lower corner, which lies past this end
        let along = (q - p).normalize();
        let sq_down = DVec2::new(-along.y, along.x);
        let sq_down = if sq_down.y > 0.0 { -sq_down } else { sq_down };
        let corner = p + sq_down * ob.depth;
        // where the other's underside meets this one's
        let ob_bottom = |x: f64| p.y + os * (x - p.x) - ohv;
        let x = (p.y - os * p.x - ohv + hv) / (slope - os);
        let meet = DVec2::new(x, slope * x - hv);
        debug_assert!((ob_bottom(x) - meet.y).abs() < 1e-6);
        return Some(vec![t, corner, meet]);
    }
    None
}

/// A sloped member from `a` to `b` in plan rising `angle` degrees from
/// `a`: how far its end rises above its start.
pub fn rise_for(a: DVec2, b: DVec2, angle: f64) -> f64 {
    a.distance(b) * angle.to_radians().tan()
}

// ---------------------------------------------------------------- positions

/// One position of the timber list (výkaz reziva) or the steel list:
/// members alike in what they are, their section, grade and length (George's
/// sample: D-01 and D-02 are both wall plates 150/150, 6,420 and 2,900 m).
#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    /// `D-01`, `O-03`, or a typed mark.
    pub mark: String,
    pub role: Role,
    pub section: SectionData,
    pub grade: String,
    /// Each one's length, m.
    pub length: f64,
    pub members: Vec<ElementId>,
    /// Bracing rods with a turnbuckle.
    pub turnbuckles: usize,
    /// Tie rods' couplers, all of them.
    pub couplers: usize,
    /// A truss's shape ([`crate::truss::shape_key`]); empty for others.
    pub key: String,
}

impl Position {
    pub fn count(&self) -> usize {
        self.members.len()
    }
    /// Timber volume of all of them, m³.
    pub fn volume(&self) -> f64 {
        self.section.area * self.length * self.count() as f64
    }
    /// Steel mass of all of them, kg: a tie rod's by its rod's length
    /// between the fork ends ([`TieRodSize::rod_length`]; the forks,
    /// pins and couplers, whose masses the ETA gives not, left out).
    pub fn mass(&self) -> Option<f64> {
        let len = match (self.role, tie_rod(&self.section.name)) {
            (Role::TieRod, Some(t)) => t.rod_length(self.length),
            _ => self.length,
        };
        self.section.mass.map(|m| m * len * self.count() as f64)
    }
    /// The surface of all of them painted, m²: their sides along the
    /// length (the ends left out).
    pub fn paint_area(&self) -> f64 {
        self.section.paint_perimeter() * self.length * self.count() as f64
    }
}

fn mm(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

/// The positions of the timber (`timber`) or the steel: by what they are
/// (in [`Role`]'s order), then section, then the longest first; numbered
/// D-01… or O-01… unless a mark is typed.
pub fn positions(model: &Model, timber: bool) -> Vec<Position> {
    let mut out: Vec<Position> = vec![];
    for e in model.iter() {
        let Some(f) = of(e) else { continue };
        if f.role.is_timber() != timber {
            continue;
        }
        let Some(s) = section(&f.section) else {
            continue;
        };
        let len = length(model, e);
        let key = crate::truss::shape_key(model, e);
        let same = |p: &Position| {
            p.key == key
                && p.role == f.role
                && p.section.name == s.name
                && p.grade == f.grade
                && mm(p.length) == mm(len)
                && p.mark == f.mark.clone().unwrap_or_default()
        };
        let tb = (f.role == Role::BracingRod && f.turnbuckle) as usize;
        let cp = if f.role == Role::TieRod {
            f.couplers as usize
        } else {
            0
        };
        match out.iter_mut().find(|p| same(p)) {
            Some(p) => {
                p.members.push(e.id);
                p.turnbuckles += tb;
                p.couplers += cp;
            }
            None => out.push(Position {
                mark: f.mark.clone().unwrap_or_default(),
                role: f.role,
                section: s,
                grade: f.grade.clone(),
                length: len,
                members: vec![e.id],
                turnbuckles: tb,
                couplers: cp,
                key,
            }),
        }
    }
    let rank = |r: Role| {
        Role::TIMBER
            .iter()
            .chain(Role::STEEL.iter())
            .position(|x| *x == r)
            .unwrap_or(99)
    };
    out.sort_by(|a, b| {
        rank(a.role)
            .cmp(&rank(b.role))
            .then_with(|| a.section.name.cmp(&b.section.name))
            .then_with(|| mm(b.length).cmp(&mm(a.length)))
    });
    let mut n = 0;
    for p in out.iter_mut() {
        if p.mark.is_empty() {
            n += 1;
            p.mark = format!("{}-{n:02}", p.role.prefix());
        }
    }
    out
}

/// The position mark of member `id` and its label on a drawing:
/// ("K1", "K1 krokva 80/160" is the caller's to translate).
pub fn mark_of(model: &Model, id: ElementId) -> Option<(String, String)> {
    let e = model.get(id)?;
    let f = of(e)?;
    let p = positions(model, f.role.is_timber())
        .into_iter()
        .find(|p| p.members.contains(&id))?;
    Some((p.mark, section_label(&p.section)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ETA-05/0207 Annex B11 against its own formula (Annex A.1):
    /// Ft,Rd = min(A·fy/γM0; 0,9·As·fu/γM2), γM0 1,00, γM2 1,25, fy and
    /// fu of Annex B2, As of the ISO metric thread, A the rod's least
    /// unthreaded section (a rolled thread's dr, a cut one's ds).
    #[test]
    fn tie_rod_resistance_matches_eta_formula() {
        let pitch = [
            (6, 1.0),
            (8, 1.25),
            (10, 1.5),
            (12, 1.75),
            (16, 2.0),
            (20, 2.5),
            (24, 3.0),
            (27, 3.0),
            (30, 3.5),
            (36, 4.0),
            (42, 4.5),
            (48, 5.0),
            (52, 5.0),
            (56, 5.5),
            (60, 5.5),
            (64, 6.0),
            (76, 6.0),
            (85, 6.0),
            (95, 6.0),
        ];
        let fyu = [
            (520.0, 720.0),
            (470.0, 700.0),
            (460.0, 625.0),
            (355.0, 510.0),
        ];
        let mut n = 0;
        for t in TIE_RODS {
            let p = pitch.iter().find(|x| x.0 == t.thread).unwrap().1;
            let d = t.thread as f64;
            let (d2, d3) = (d - 0.649519 * p, d - 1.226869 * p);
            let a_s = std::f64::consts::PI / 4.0 * ((d2 + d3) / 2.0).powi(2);
            for (k, (fy, fu)) in fyu.iter().enumerate() {
                let Some(ft) = t.ft_rd[k] else { continue };
                let thread = 0.9 * a_s * fu / 1.25 / 1000.0;
                let ok = [t.dr, t.ds].iter().any(|dd| {
                    let a = std::f64::consts::PI / 4.0 * dd * dd * fy / 1000.0;
                    (a.min(thread) - ft).abs() / ft < 0.003
                });
                assert!(ok, "M{} grade {k}: {ft}", t.thread);
                n += 1;
            }
        }
        assert_eq!(n, 2 * 4 + 15 * 3);
    }

    #[test]
    fn tie_rod_sections_and_lengths() {
        let s = section("M20").unwrap();
        assert_eq!(s.name, "M20");
        assert_eq!(s.shape, Shape::Bar);
        assert!((s.b - 0.020).abs() < 1e-9);
        let t = tie_rod("M20").unwrap();
        assert_eq!(t.resistance("S460"), Some(110.2));
        assert_eq!(t.resistance("S355"), None);
        assert_eq!(t.grades(), vec!["S520", "S470", "S460"]);
        assert_eq!(tie_rod("M12").unwrap().grades(), vec!["S460", "S355"]);
        // 2·(110 − 27 − 8) + 2·45 = 240 mm; a coupler: one more 2·45
        assert!((t.min_length(0) - 0.240).abs() < 1e-9);
        assert!((t.min_length(1) - 0.330).abs() < 1e-9);
        // rod between the forks: 3 m less 2·(110 − 27)
        assert!((t.rod_length(3.0) - 2.834).abs() < 1e-9);
        assert_eq!(section_names(Role::TieRod).len(), 19);
        assert!(Role::TieRod.is_rod() && !Role::TieRod.is_timber());
        assert_eq!(Framing::new(Role::TieRod).grade, "S460");
        assert_eq!(Role::ALL.last(), Some(&Role::TieRod));
    }

    #[test]
    fn timber_properties_are_worked_out_from_b_and_h() {
        let s = section("100/160").unwrap();
        assert_eq!(s.name, "100/160");
        assert!((s.area - 0.016).abs() < 1e-12);
        // b h³ / 12 = 0.1 · 0.16³ / 12 = 3.4133e-5 m⁴
        assert!((s.iy - 3.413_333e-5).abs() < 1e-9);
        assert!((s.wy - 0.1 * 0.16 * 0.16 / 6.0).abs() < 1e-12);
        assert_eq!(section("KVH 80 × 160").unwrap().source, "DEKWOOD KVH");
    }

    #[test]
    fn a_bar_weighs_its_area_times_steel_density() {
        let s = section("Ø 16").unwrap();
        // π · 0.008² · 7850 = 1.578 kg/m
        assert!((s.mass.unwrap() - 1.5783).abs() < 1e-3);
    }

    #[test]
    fn rise_follows_the_angle() {
        let r = rise_for(DVec2::ZERO, DVec2::new(4.0, 0.0), 45.0);
        assert!((r - 4.0).abs() < 1e-9);
    }

    fn rafter(cuts: [EndCut; 2]) -> (Model, Element) {
        use crate::{Beam, Level, Transaction};
        let lv = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let mut m = Model::from_elements([lv]).unwrap();
        // 4 m in plan rising 2 m, 80/200
        let mut b = Beam::new(l, DVec2::ZERO, DVec2::new(4.0, 0.0));
        b.rise = [0.0, 2.0];
        let mut f = Framing::new(Role::Rafter);
        f.section = "80/200".into();
        f.cuts = cuts;
        let mut e = Element::new("r", ElementKind::Beam(b));
        apply(&mut e, f);
        Transaction::new("t")
            .insert(e.clone())
            .apply(&mut m)
            .unwrap();
        let e = m.get(e.id).unwrap().clone();
        (m, e)
    }

    #[test]
    fn the_eaves_cuts_as_george_sketched_them() {
        let s = 0.5f64;
        let hv = 0.2 * (1.0 + s * s).sqrt();
        // plumb: the start's cut straight down from the top
        let (m, e) = rafter([EndCut::Plumb, EndCut::Square]);
        let p = side_profile(&m, &e).unwrap();
        let start: Vec<_> = p.points.iter().rev().take(2).collect();
        assert!(start.iter().all(|q| q.x.abs() < 1e-9));
        assert!(p
            .points
            .iter()
            .any(|q| (q.y + hv).abs() < 1e-9 && q.x.abs() < 1e-9));
        // square: its lower corner square to the axis, inside the end
        let (m, e) = rafter([EndCut::Square, EndCut::Square]);
        let p = side_profile(&m, &e).unwrap();
        let corner = p.points[p.points.len() - 2];
        let d = DVec2::new(1.0, s).normalize();
        assert!(corner.dot(d).abs() < 1e-9 && corner.x > 0.0);
        // plumb and level: down to that corner's height, then in to it
        let (m, e) = rafter([EndCut::PlumbLevel, EndCut::Square]);
        let p = side_profile(&m, &e).unwrap();
        let n = p.points.len();
        let (c, l, t) = (p.points[n - 3], p.points[n - 2], p.points[n - 1]);
        assert!(t.length() < 1e-9 && l.x.abs() < 1e-9 && (l.y - c.y).abs() < 1e-9);
        assert!((c - corner).length() < 1e-9);
    }

    #[test]
    fn a_rafter_fitted_at_the_ridge_takes_in_the_one_running_through() {
        use crate::Transaction;
        let (mut m, e) = rafter([EndCut::Square, EndCut::Square]);
        let ElementKind::Beam(b) = &e.kind else {
            panic!()
        };
        // its pair from the other side, meeting at the ridge
        let mut o = b.clone();
        o.start = DVec2::new(8.0, 0.0);
        o.end = DVec2::new(4.0, 0.0);
        if let Some(f) = &mut o.framing {
            f.cuts = [EndCut::Square, EndCut::Fitted];
        }
        let oe = Element::new("r2", ElementKind::Beam(o));
        Transaction::new("t")
            .insert(oe.clone())
            .apply(&mut m)
            .unwrap();
        let p = side_profile(&m, m.get(oe.id).unwrap()).unwrap();
        // its end: the ridge, the other's square cut's lower corner past
        // the ridge on this side, then under the other's underside back
        // to the ridge's plumb line
        let (t, c, q) = (p.points[0], p.points[1], p.points[2]);
        assert!((t.x - 4.0).abs() < 1e-9);
        assert!(c.x < 4.0 && c.y < t.y);
        assert!((q.x - 4.0).abs() < 1e-6, "{q:?}");
        // the piece to order runs to the ridge on its top edge
        assert!((length(&m, m.get(oe.id).unwrap()) - (4.0f64.powi(2) + 4.0).sqrt()).abs() < 1e-6);
    }

    #[test]
    fn a_rafter_is_seated_on_the_wall_plate_it_crosses() {
        use crate::{Beam, Transaction};
        let (mut m, e) = rafter([EndCut::Square, EndCut::Square]);
        let p0 = side_profile(&m, &e).unwrap();
        let (s, hv) = (0.5, 0.2 * 1.25f64.sqrt());
        // a plate 150/150 across it at 1 m, its top where the rafter's
        // underside passes its uphill edge
        let ElementKind::Beam(rb) = &e.kind else {
            panic!()
        };
        let zs = p0.origin.z + s * 1.075 - hv;
        let mut b = Beam::new(rb.level, DVec2::new(1.0, -1.0), DVec2::new(1.0, 1.0));
        let mut f = Framing::new(Role::WallPlate);
        f.section = "150/150".into();
        let mut w = Element::new("p", ElementKind::Beam(b.clone()));
        apply(&mut w, f.clone());
        let (a, _) = b.axis(&m);
        b.top_offset += a.z - zs;
        let mut w = Element::new("p", ElementKind::Beam(b));
        apply(&mut w, f);
        Transaction::new("t")
            .insert(w.clone())
            .apply(&mut m)
            .unwrap();
        let p = side_profile(&m, &e).unwrap();
        assert_eq!(p.seats.len(), 1);
        assert_eq!(p.seats[0].support, w.id);
        // as deep as the plate's width runs down the slope, square to it
        assert!((p.seats[0].depth - 0.15 * s / 1.25f64.sqrt()).abs() < 1e-6);
        // a level seat over the plate's width, a plumb face at its
        // downhill edge
        let z = zs - p.origin.z;
        let near = |x: f64, y: f64| {
            p.points
                .iter()
                .any(|q| (q.x - x).abs() < 1e-6 && (q.y - y).abs() < 1e-6)
        };
        assert!(near(1.075, z) && near(0.925, z) && near(0.925, s * 0.925 - hv));
        assert_eq!(p.points.len(), p0.points.len() + 3);
        // without the seat, none
        let mut m2 = m.clone();
        let mut e2 = e.clone();
        if let ElementKind::Beam(b) = &mut e2.kind {
            b.framing.as_mut().unwrap().seat = false;
        }
        Transaction::new("t")
            .replace(e.clone(), e2.clone())
            .apply(&mut m2)
            .unwrap();
        assert!(side_profile(&m2, &e2).unwrap().seats.is_empty());
    }

    #[test]
    fn a_bolt_keeps_its_distance_from_the_collar_end() {
        use crate::{Beam, Transaction};
        let (mut m, e) = rafter([EndCut::Square, EndCut::Square]);
        let p0 = side_profile(&m, &e).unwrap();
        let ElementKind::Beam(rb) = &e.kind else {
            panic!()
        };
        // a collar tie 50/200 alongside it, level, from 1 m to 2 m, its
        // top at the rafter's top at 2 m
        let zt = p0.origin.z + 0.5 * 2.0;
        let mut b = Beam::new(rb.level, DVec2::new(1.0, 0.065), DVec2::new(2.0, 0.065));
        let mut f = Framing::new(Role::Collar);
        f.section = "50/200".into();
        let mut c = Element::new("c", ElementKind::Beam(b.clone()));
        apply(&mut c, f.clone());
        let (a, _) = b.axis(&m);
        b.top_offset += a.z - zt;
        let mut c = Element::new("c", ElementKind::Beam(b));
        apply(&mut c, f);
        Transaction::new("t")
            .insert(c.clone())
            .apply(&mut m)
            .unwrap();
        let bs = bolts(&m);
        assert_eq!(bs.len(), 1);
        let bolt = &bs[0];
        assert_eq!(bolt.collars, vec![c.id]);
        // along the level tie to its end at 2 m; across it to its
        // nearer edge
        let (end, edge) = bolt_clearance(&m, bolt, &c).unwrap();
        assert!((end - (2.0 - bolt.at.x)).abs() < 1e-9);
        let dz = zt - bolt.at.z;
        assert!((edge - dz.min(0.2 - dz)).abs() < 1e-9);
        assert!(end > 0.0 && edge > 0.0);
        // in the rafter: square to its slope to its nearer edge
        let (_, re) = bolt_clearance(&m, bolt, &e).unwrap();
        assert!(re > 0.0 && re < 0.1);
        // DIN 440 R washers are 3d across and 0,3d thick up to M20, not M24
        assert!(BOLT_PARTS[..4].iter().all(washer_fits));
        assert!(!washer_fits(&BOLT_PARTS[4]));
    }

    #[test]
    fn timber_keeps_50_mm_from_a_chimney() {
        use crate::{Part, Roof, RoofShape, Transaction};
        let (mut m, e) = rafter([EndCut::Square, EndCut::Square]);
        let ElementKind::Beam(rb) = &e.kind else {
            panic!()
        };
        let l = rb.level;
        let roof = Roof::new(
            l,
            crate::polygon::rectangle(DVec2::new(-1.0, -3.0), DVec2::new(5.0, 3.0)),
            RoofShape::Gable,
        );
        let stack = |y: f64| {
            Element::new(
                "Komín",
                ElementKind::Part(Part::extrusion(
                    l,
                    crate::polygon::rectangle(DVec2::new(1.5, y), DVec2::new(2.1, y + 0.5)),
                    0.0,
                    20.0,
                )),
            )
        };
        // 30 mm off the rafter's side (it is 80 wide on y = 0)
        let near = stack(0.07);
        Transaction::new("t")
            .insert(Element::new("r", ElementKind::Roof(roof)))
            .insert(near.clone())
            .apply(&mut m)
            .unwrap();
        assert_eq!(chimneys(&m).len(), 1);
        let (id, gap) = chimney_too_near(&m, &e).unwrap();
        assert_eq!(id, near.id);
        assert!((gap - 0.03).abs() < 1e-9);
        // 100 mm off: far enough
        Transaction::new("t")
            .replace(near.clone(), {
                let mut f = stack(0.14);
                f.id = near.id;
                f
            })
            .apply(&mut m)
            .unwrap();
        assert!(chimney_too_near(&m, &e).is_none());
    }

    #[test]
    fn laths_cover_the_slopes_and_counter_laths_run_along_the_rafters() {
        use crate::{Battens, Roof, RoofShape, Transaction};
        let (mut m, e) = rafter([EndCut::Square, EndCut::Square]);
        let ElementKind::Beam(rb) = &e.kind else {
            panic!()
        };
        let mut roof = Roof::new(
            rb.level,
            crate::polygon::rectangle(DVec2::new(-1.0, -3.0), DVec2::new(5.0, 3.0)),
            RoofShape::Gable,
        );
        // one pitch all round: the slopes are the plan over its cosine
        let plan = roof.plan_area();
        let slopes = roof.slope_area();
        assert!((slopes - plan / roof.pitch.to_radians().cos()).abs() < 1e-6);
        roof.battens = Some(Battens::default());
        Transaction::new("t")
            .insert(Element::new("r", ElementKind::Roof(roof)))
            .apply(&mut m)
            .unwrap();
        let runs = batten_runs(&m);
        assert_eq!(runs.len(), 1);
        assert!((runs[0].laths - slopes / 0.3353).abs() < 1e-6);
        assert!((runs[0].counter - length(&m, &e)).abs() < 1e-9);
    }

    #[test]
    fn the_laps_as_george_sketched_them() {
        // the lower part runs on at the end, 2v long by default
        let (m, e) = rafter([
            EndCut::Square,
            EndCut::Lap {
                length: 0.0,
                upper: false,
                style: LapStyle::Oblique,
            },
        ]);
        let p = side_profile(&m, &e).unwrap();
        let hv = 0.2 * 1.25f64.sqrt();
        let top = |x: f64| 0.5 * x;
        let (a, b, c, d) = (p.points[0], p.points[1], p.points[2], p.points[3]);
        assert!((a.x - 3.6).abs() < 1e-9 && (a.y - top(3.6)).abs() < 1e-9);
        assert!((b.x - 3.6).abs() < 1e-9 && (b.y - (top(3.6) - 0.2 * hv)).abs() < 1e-9);
        assert!((c.x - 4.0).abs() < 1e-9 && (c.y - (top(4.0) - 0.8 * hv)).abs() < 1e-9);
        assert!((d.x - 4.0).abs() < 1e-9 && (d.y - (top(4.0) - hv)).abs() < 1e-9);
        // the other piece, its upper part running on, meets it on the same
        // faces turned end for end
        let (faces, whole) = LapStyle::SlantedShoulders.faces(0.4, 0.2);
        assert!((whole - 0.5).abs() < 1e-12);
        assert_eq!(faces[0], (0.05, 0.0));
        assert_eq!(faces[3], (0.45, 1.0));
    }

    #[test]
    fn a_tenon_runs_on_out_of_its_face() {
        let (m, e) = rafter([EndCut::Plumb, EndCut::Square]);
        let l0 = length(&m, &e);
        let mut e2 = e.clone();
        if let ElementKind::Beam(b) = &mut e2.kind {
            b.framing.as_mut().unwrap().tenons = [0.05, 0.0];
        }
        let p = side_profile(&m, &e2).unwrap();
        assert_eq!(p.tenons.len(), 1);
        // 5 cm out square to the plumb face
        assert!(p.tenons[0].iter().any(|q| (q.x + 0.05).abs() < 1e-9));
        assert!((length(&m, &e2) - l0 - 0.05 * 1.25f64.sqrt()).abs() < 1e-9);
    }
}
