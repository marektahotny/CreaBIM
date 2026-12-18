//! A road or a footpath laid along its axis (George 2026-12-18: "a
//! prijazdovu komunikaciu vieme kreslit? obluky, polomery, zasady,
//! skladby podla zatazenia" … "vies pouzit tu ktoru mame ako navrh
//! normy?" … "zahrn do tohoto aj chodniky"): a hard landscape area
//! ([`crate::site::SiteForm::Area`]) whose outline is made from an axis,
//! its width and a radius at each bend, widened on the inside of each
//! curve, and checked against the sources we have.
//!
//! Sources (all public):
//! - Návrh STN 73 6110 na verejné prerokovanie (SKSI; George 2026-12-17:
//!   "sprav to ako je to v navrhu normy, bolo to tak schvalene"):
//!   tab. 15 smallest radii by design speed, 7.6.5 length of a
//!   transition L = vn, 7.10.3 a ramp half in the straight and half in
//!   the curve, tab. 43 one-lane two-way road MOK 3,75/30, tab. 45
//!   two-lane access roads 4,50 to 6,50 m, tab. 50 widening of a lane in
//!   a curve, tab. 52 footpaths shared with cyclists, tab. 59 kerb
//!   heights, tab. 60 smallest kerb radii on the inside of a curve,
//!   11.3 footpaths, 7.7.6 their cross fall.
//! - TP 73 6110 Projektovanie miestnych ciest (MD SR 2024), tab. 30
//!   widening at radii 10 to 20 m.
//! - TP 73 6101 (MD SR), 7.3.2.3: a widening is made and taken back
//!   linearly over the length of the transition.
//! - Decree 94/2004 Z. z. § 82 (3): an access road for fire vehicles at
//!   least 3 m wide.
//!
//! Where the sources leave it open we say so in the check: the whole
//! widening of the lanes goes on the inside of the curve; with no
//! transition curve (a plain arc, as access roads have) it is ramped over
//! L = vn metres, half before the curve and half in it.

use glam::DVec2;
use serde::{Deserialize, Serialize};

/// What is laid along the axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoadKind {
    /// A carriageway: lanes and an edge strip each side.
    #[default]
    Road,
    /// A footpath (návrh STN 73 6110, 11.3).
    Footpath,
    /// A footpath shared with cyclists (tab. 52).
    SharedPath,
}

impl RoadKind {
    pub const ALL: [RoadKind; 3] = [RoadKind::Road, RoadKind::Footpath, RoadKind::SharedPath];

    pub fn label(self) -> &'static str {
        match self {
            RoadKind::Road => "Road",
            RoadKind::Footpath => "Footpath",
            RoadKind::SharedPath => "Footpath shared with cyclists",
        }
    }

    pub fn is_road(self) -> bool {
        self == RoadKind::Road
    }
}

/// Which line of the road its points were clicked along (George
/// 2026-12-18: the road and its footpath fitted along the parcels'
/// lines, which an axis cannot do).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Along {
    #[default]
    Axis,
    /// Its left edge (left of the way the points were clicked).
    LeftEdge,
    RightEdge,
}

impl Along {
    pub const ALL: [Along; 3] = [Along::Axis, Along::LeftEdge, Along::RightEdge];

    pub fn label(self) -> &'static str {
        match self {
            Along::Axis => "Axis",
            Along::LeftEdge => "Left edge",
            Along::RightEdge => "Right edge",
        }
    }
}

/// The vehicles a curve's inner kerb is laid for (tab. 60).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Vehicle {
    /// Cars or lorries up to 9 m long.
    #[default]
    UpTo9,
    /// Road vehicles longer than 9 m.
    Over9,
}

impl Vehicle {
    pub const ALL: [Vehicle; 2] = [Vehicle::UpTo9, Vehicle::Over9];

    pub fn label(self) -> &'static str {
        match self {
            Vehicle::UpTo9 => "Cars or lorries up to 9 m",
            Vehicle::Over9 => "Road vehicles longer than 9 m",
        }
    }
}

/// A road or footpath: its axis in plan (the area's level), a radius at
/// each bend and its cross-section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Road {
    #[serde(default)]
    pub kind: RoadKind,
    /// The points of the line it was drawn along (`along`: its axis or
    /// an edge), plan coordinates.
    pub axis: Vec<DVec2>,
    /// Which line `axis` is.
    #[serde(default)]
    pub along: Along,
    /// That line's radius at each point, m: the ends' are not used; 0 is
    /// a sharp bend.
    #[serde(default)]
    pub radii: Vec<f64>,
    /// Lanes of a road: 1 or 2.
    #[serde(default = "one")]
    pub lanes: u8,
    /// A lane's width a, m.
    #[serde(default = "lane")]
    pub lane: f64,
    /// The edge strip e each side of a road, m.
    #[serde(default = "edge")]
    pub edge: f64,
    /// A footpath's whole width, m.
    #[serde(default = "path")]
    pub width: f64,
    /// Design speed vn, km/h.
    #[serde(default = "speed")]
    pub speed: u8,
    #[serde(default)]
    pub vehicle: Vehicle,
    /// Widen the lanes in the curves (tab. 50).
    #[serde(default = "yes")]
    pub widening: bool,
    /// Kerb height above the surface on its left and right (along the
    /// axis), m; none is no kerb.
    #[serde(default)]
    pub kerbs: [Option<f64>; 2],
    /// Whether fire vehicles drive it (§ 82); none: a road yes, a
    /// footpath no.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fire_access: Option<bool>,
    /// A footpath laid beside a road (George 2026-12-18: "chodník neviem
    /// prispôsobiť tvaru cesty"): its edge follows the road's, widening
    /// and curves included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<Box<Beside>>,
    /// Where a road is, for whether it needs footpaths (11.2.4); none:
    /// not told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// Its texts in the plan: where they were dragged, their background
    /// (George 2026-12-18: "popisy musia byť posúvateľné, … vypnúť /
    /// zapnúť pozadie textu").
    #[serde(default, skip_serializing_if = "RoadTexts::is_default")]
    pub texts: RoadTexts,
}

/// A footpath laid along a road's edge, a strip `gap` wide between them
/// (a green strip, bočný deliaci pás, 8.14.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beside {
    /// The road's area.
    pub road: crate::ElementId,
    /// On the road's left (the way its points were clicked).
    pub left: bool,
    /// Between the road's edge and the footpath, m.
    #[serde(default)]
    pub gap: f64,
    /// Where it starts along the road, m.
    #[serde(default)]
    pub from: f64,
    /// Where it ends along the road, m; none: at the road's end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// Its edge on the road's side from its start to its end, laid by
    /// [`settle`] from the road.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line: Vec<DVec2>,
}

/// Where a road is (návrh STN 73 6110, 1.1 and 11.2.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// A local road in a built-up area (or one meant for building).
    BuiltUp,
    /// A local road where no building is and no pedestrians are expected.
    Open,
    /// A private access road on a plot, not a local road (MC).
    Private,
}

impl Place {
    pub const ALL: [Place; 3] = [Place::BuiltUp, Place::Open, Place::Private];

    pub fn label(self) -> &'static str {
        match self {
            Place::BuiltUp => "Local road in a built-up area",
            Place::Open => "Local road outside a built-up area, no pedestrians",
            Place::Private => "Private access road on a plot (not a local road)",
        }
    }
}

/// A road's texts in the plan.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RoadTexts {
    /// They cover what is drawn under them; none: they do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<bool>,
    /// Texts dragged off their own place: by their key, how far, m.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moved: Vec<(String, DVec2)>,
}

impl RoadTexts {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn back(&self) -> bool {
        self.back.unwrap_or(true)
    }

    /// How far the text `key` was dragged.
    pub fn offset(&self, key: &str) -> DVec2 {
        self.moved
            .iter()
            .find(|(k, _)| k == key)
            .map_or(DVec2::ZERO, |(_, v)| *v)
    }

    /// Drag the text `key` by `by` more.
    pub fn shift(&mut self, key: &str, by: DVec2) {
        match self.moved.iter_mut().find(|(k, _)| k == key) {
            Some((_, v)) => *v += by,
            None => self.moved.push((key.to_string(), by)),
        }
    }
}

fn one() -> u8 {
    1
}
fn lane() -> f64 {
    MOK.1
}
fn edge() -> f64 {
    MOK.2
}
fn path() -> f64 {
    FOOTPATH_MIN
}
fn speed() -> u8 {
    MOK.3
}
fn yes() -> bool {
    true
}

/// Tab. 43, one-lane two-way local road with edge strips and passing
/// places, category MOK: b 3,75 m, a 2,75 m, e 0,50 m, vn 30 km/h.
pub const MOK: (f64, f64, f64, u8) = (3.75, 2.75, 0.50, 30);
/// 8.6.9, tab. 45: two-lane access roads 4,50 to 6,50 m.
pub const TWO_LANE_MIN: f64 = 4.50;
/// 11.3.3: the least free width of a footpath.
pub const FOOTPATH_MIN: f64 = 1.50;
/// 11.3.1: the basic width of a pedestrian's strip.
pub const PEDESTRIAN_STRIP: f64 = 0.75;
/// Tab. 52: the least width of a footpath shared with cyclists (up to
/// 70 pedestrians and cyclists an hour).
pub const SHARED_MIN: f64 = 2.50;
/// Decree 94/2004 § 82 (3): the least free width for fire vehicles.
pub const FIRE_WIDTH: f64 = 3.0;

/// Tab. 15: the smallest radius at design speed vn with a superelevation
/// of 7 %.
pub fn min_radius(speed: u8) -> Option<f64> {
    match speed {
        20 => Some(10.0),
        30 => Some(25.0),
        40 => Some(50.0),
        50 => Some(80.0),
        _ => None,
    }
}

/// The design speeds tab. 15 gives.
pub const SPEEDS: [u8; 4] = [20, 30, 40, 50];

/// Radii of tab. 50 and of TP 73 6110 tab. 30, largest first.
const WIDEN_R: [f64; 17] = [
    250.0, 200.0, 175.0, 150.0, 125.0, 100.0, 90.0, 80.0, 70.0, 60.0, 50.0, 40.0, 30.0, 25.0, 20.0,
    15.0, 10.0,
];
/// The widening of a lane 2,75 / 3,00 / 3,25 m wide at those radii (tab.
/// 50 to 25 m, TP 73 6110 tab. 30 from 20 m; "-" is 0).
const WIDEN: [[f64; 17]; 3] = [
    [
        0.50, 0.55, 0.60, 0.60, 0.65, 0.75, 0.80, 0.85, 0.85, 0.95, 1.05, 1.15, 1.30, 1.45, 1.60,
        1.75, 1.90,
    ],
    [
        0.25, 0.30, 0.35, 0.35, 0.40, 0.50, 0.55, 0.60, 0.60, 0.70, 0.80, 0.90, 1.05, 1.20, 1.35,
        1.50, 1.65,
    ],
    [
        0.0, 0.05, 0.10, 0.10, 0.15, 0.25, 0.30, 0.35, 0.35, 0.45, 0.55, 0.65, 0.80, 0.95, 1.10,
        1.25, 1.40,
    ],
];

/// How much a lane widens in a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Widening {
    /// A lane widens this much, m, by the source's row and radius (the
    /// row of the lane's width or the next narrower, the radius tabulated
    /// next below the curve's).
    Lane {
        value: f64,
        row: f64,
        radius: f64,
        /// TP 73 6110 tab. 30, else návrh STN 73 6110 tab. 50.
        tp: bool,
    },
    /// The radius is over 250 m: tab. 50 gives none.
    Large,
    /// The radius is under 10 m: no table goes so low.
    Small,
    /// A lane wider than 3,25 m widens by STN 73 6102 (not ours).
    Wide,
}

/// The widening of a lane `a` wide in a curve of radius `r` (in the
/// axis).
pub fn lane_widening(a: f64, r: f64) -> Widening {
    let row = if a <= 2.75 + 1e-9 {
        0
    } else if a <= 3.0 + 1e-9 {
        1
    } else if a <= 3.25 + 1e-9 {
        2
    } else {
        return Widening::Wide;
    };
    if r > 250.0 + 1e-9 {
        return Widening::Large;
    }
    let Some(i) = WIDEN_R.iter().position(|x| *x <= r + 1e-9) else {
        return Widening::Small;
    };
    Widening::Lane {
        value: WIDEN[row][i],
        row: [2.75, 3.0, 3.25][row],
        radius: WIDEN_R[i],
        tp: WIDEN_R[i] < 25.0 - 1e-9,
    }
}

/// Tab. 60: the smallest kerb radius on the inside of a curve turning by
/// `angle` degrees, interpolated and rounded to whole metres as its note
/// says; none past 150°.
pub fn min_kerb_radius(angle: f64, vehicle: Vehicle) -> Option<f64> {
    const A: [f64; 9] = [30.0, 45.0, 60.0, 75.0, 90.0, 105.0, 120.0, 135.0, 150.0];
    const UP_TO_9: [f64; 9] = [36.0, 18.0, 8.0, 7.0, 7.0, 7.0, 7.0, 6.0, 6.0];
    const OVER_9: [f64; 9] = [45.0, 28.0, 15.0, 14.0, 12.0, 11.0, 11.0, 10.0, 10.0];
    let v = match vehicle {
        Vehicle::UpTo9 => &UP_TO_9,
        Vehicle::Over9 => &OVER_9,
    };
    if angle <= A[0] {
        return Some(v[0]);
    }
    if angle > A[8] + 1e-9 {
        return None;
    }
    let i = A.iter().position(|x| *x >= angle - 1e-9)?;
    if (A[i] - angle).abs() < 1e-9 {
        return Some(v[i]);
    }
    let t = (angle - A[i - 1]) / (A[i] - A[i - 1]);
    Some((v[i - 1] + (v[i] - v[i - 1]) * t).round())
}

/// A bend of the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    /// The axis's point it rounds.
    pub vertex: usize,
    /// The radius set, m.
    pub set: f64,
    /// The radius laid, m (of the line drawn along): the one set, less
    /// where it would not fit between its neighbours.
    pub radius: f64,
    /// The axis's radius there, m.
    pub axis_radius: f64,
    /// Whether the widening goes on the left (the inside of the curve,
    /// unless that edge is the one drawn along: then the outside).
    pub widen_left: bool,
    /// How far the axis turns, degrees.
    pub angle: f64,
    /// Whether it turns left (its inside is on the left).
    pub left: bool,
    /// Where it starts and ends along the axis, m.
    pub from: f64,
    pub to: f64,
    /// A lane's widening by the tables.
    pub lane: Widening,
    /// The whole widening laid on its inside, m.
    pub widening: f64,
    /// The share of it reached in the middle of the curve (less than 1
    /// where the curve is shorter than the ramps).
    pub reached: f64,
    /// Where it is laid smaller than set: the segment too short for it.
    pub room: Option<Room>,
}

/// The segment between points `a` and `b` (indices) of the line drawn
/// along, `have` long, where an arc needs `need` (with its neighbour's,
/// where they share it) to be laid as set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub a: usize,
    pub b: usize,
    pub have: f64,
    pub need: f64,
    /// Both its ends are bends.
    pub shared: bool,
}

/// A piece of the axis.
#[derive(Clone, Copy, Debug)]
enum Piece {
    Line {
        a: DVec2,
        u: DVec2,
        from: f64,
        to: f64,
    },
    Arc {
        c: DVec2,
        r: f64,
        start: f64,
        /// +1 counter-clockwise.
        sign: f64,
        from: f64,
        to: f64,
    },
}

impl Piece {
    fn range(&self) -> (f64, f64) {
        match *self {
            Piece::Line { from, to, .. } | Piece::Arc { from, to, .. } => (from, to),
        }
    }

    /// The point at `s` and the axis's left normal there.
    fn at(&self, s: f64) -> (DVec2, DVec2) {
        match *self {
            Piece::Line { a, u, from, .. } => (a + u * (s - from), u.perp()),
            Piece::Arc {
                c,
                r,
                start,
                sign,
                from,
                ..
            } => {
                let f = start + sign * (s - from) / r;
                let radial = DVec2::new(f.cos(), f.sin());
                // the left of the way along: towards the centre turning
                // left, away from it turning right
                (c + radial * r, -radial * sign)
            }
        }
    }
}

impl Road {
    /// A road or footpath of `kind` along `axis`, the way the sources set
    /// it out: a road as tab. 43's MOK, its bends at tab. 15's radius for
    /// its speed; a footpath 1,50 m (11.3.3), shared 2,50 m (tab. 52),
    /// its bends sharp.
    pub fn new(kind: RoadKind, axis: Vec<DVec2>) -> Self {
        let r = match kind {
            RoadKind::Road => min_radius(MOK.3).unwrap_or(0.0),
            _ => 0.0,
        };
        Self {
            kind,
            radii: vec![r; axis.len()],
            axis,
            along: Along::Axis,
            lanes: 1,
            lane: MOK.1,
            edge: MOK.2,
            width: match kind {
                RoadKind::SharedPath => SHARED_MIN,
                _ => FOOTPATH_MIN,
            },
            speed: MOK.3,
            vehicle: Vehicle::UpTo9,
            widening: kind.is_road(),
            kerbs: [None, None],
            fire_access: None,
            beside: None,
            place: None,
            texts: RoadTexts::default(),
        }
    }

    /// The line its outline is laid from: a footpath beside a road's,
    /// else the one clicked.
    pub fn line(&self) -> &[DVec2] {
        match &self.beside {
            Some(b) if b.line.len() >= 2 => &b.line,
            _ => &self.axis,
        }
    }

    /// Its whole width without widening, m.
    pub fn total_width(&self) -> f64 {
        match self.kind {
            RoadKind::Road => f64::from(self.lanes.max(1)) * self.lane + 2.0 * self.edge,
            _ => self.width,
        }
    }

    /// How far its left and right edges are from the line drawn along,
    /// without widening, m.
    pub fn offsets(&self) -> (f64, f64) {
        let b = self.total_width();
        match self.along {
            Along::Axis => (b / 2.0, b / 2.0),
            Along::LeftEdge => (0.0, b),
            Along::RightEdge => (b, 0.0),
        }
    }

    pub fn is_fire_access(&self) -> bool {
        self.fire_access.unwrap_or(self.kind.is_road())
    }

    /// The radius set at point `i`.
    pub fn radius_at(&self, i: usize) -> f64 {
        self.radii.get(i).copied().unwrap_or(0.0).max(0.0)
    }

    /// The axis's pieces and its bends.
    fn layout(&self) -> (Vec<Piece>, Vec<Curve>, Vec<(f64, usize)>) {
        let src = self.line();
        let beside = !std::ptr::eq(src.as_ptr(), self.axis.as_ptr());
        let pts: Vec<DVec2> = {
            let mut v: Vec<DVec2> = vec![];
            for p in src {
                if v.last().is_none_or(|q| q.distance(*p) > 1e-6) {
                    v.push(*p);
                }
            }
            v
        };
        let n = pts.len();
        let mut pieces = vec![];
        let mut curves = vec![];
        // sharp bends: where along the axis, and which point
        let mut sharp = vec![];
        if n < 2 {
            return (pieces, curves, sharp);
        }
        let (dl, dr) = self.offsets();
        // the axis lies this far left of the line drawn along
        let shift = (dl - dr) / 2.0;
        // each inner point's tangent length and arc
        struct Bend {
            t: f64,
            r: f64,
            set: f64,
            angle: f64,
            left: bool,
            vertex: usize,
            room: Option<Room>,
        }
        // what each inner point asks for: its turn, its radius set and
        // the tangent that radius needs
        struct Want {
            theta: f64,
            cross: f64,
            tan: f64,
            set: f64,
            t: f64,
            vertex: usize,
        }
        let seg: Vec<f64> = (0..n - 1).map(|k| pts[k].distance(pts[k + 1])).collect();
        let wants: Vec<Option<Want>> = (0..n)
            .map(|i| {
                if i == 0 || i == n - 1 {
                    return None;
                }
                let u1 = (pts[i] - pts[i - 1]).normalize();
                let u2 = (pts[i + 1] - pts[i]).normalize();
                let theta = u1.dot(u2).clamp(-1.0, 1.0).acos();
                if theta < 1e-6 {
                    return None;
                }
                // which of the axis's points this is (the ones dropped as
                // doubles do not count)
                let vertex = src
                    .iter()
                    .position(|p| p.distance(pts[i]) <= 1e-6)
                    .unwrap_or(i);
                let set = if beside { 0.0 } else { self.radius_at(vertex) };
                let tan = (theta / 2.0).tan();
                Some(Want {
                    theta,
                    cross: u1.perp_dot(u2),
                    tan,
                    set,
                    t: set * tan,
                    vertex,
                })
            })
            .collect();
        let want_t = |i: usize| wants[i].as_ref().map_or(0.0, |w| w.t);
        // a segment between two bends is shared: first each gets half of
        // it, then what the other leaves (George 2026-12-18: "zväčšujem
        // oblúk, ale už sa nič nedeje")
        let end_seg = |k: usize| k == 0 || k + 1 == n - 1;
        let half: Vec<f64> = (0..n)
            .map(|i| {
                if wants[i].is_none() {
                    return 0.0;
                }
                let l = if end_seg(i - 1) {
                    seg[i - 1]
                } else {
                    seg[i - 1] / 2.0
                };
                let r = if end_seg(i) { seg[i] } else { seg[i] / 2.0 };
                want_t(i).min(l).min(r)
            })
            .collect();
        let caps: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                if wants[i].is_none() {
                    return (0.0, 0.0);
                }
                let l = if end_seg(i - 1) {
                    seg[i - 1]
                } else {
                    seg[i - 1] - half[i - 1]
                };
                let r = if end_seg(i) {
                    seg[i]
                } else {
                    seg[i] - half[i + 1]
                };
                (l, r)
            })
            .collect();
        let mut bends: Vec<Option<Bend>> = (0..n).map(|_| None).collect();
        for i in 1..n - 1 {
            let Some(w) = &wants[i] else {
                continue;
            };
            let (cl, cr) = caps[i];
            let fit = cl.min(cr) / w.tan;
            let mut r = w.set.min(fit);
            // an arc too tight for the road's inner side folds it
            let inner = if w.cross > 0.0 { dl } else { dr };
            if r > 1e-6 && r < inner + 0.01 {
                r = (inner + 0.01).min(fit);
            }
            // what keeps it smaller than set: the shorter side's room
            let room = (r + 1e-6 < w.set).then(|| {
                let left = cl <= cr;
                let k = if left { i - 1 } else { i };
                let other = if left { k } else { k + 1 };
                let need = w.t + if end_seg(k) { 0.0 } else { want_t(other) };
                Room {
                    a: k,
                    b: k + 1,
                    have: seg[k],
                    need,
                    shared: !end_seg(k),
                }
            });
            let r = r.max(0.0);
            bends[i] = Some(Bend {
                t: r * w.tan,
                r,
                set: w.set,
                angle: w.theta.to_degrees(),
                left: w.cross > 0.0,
                vertex: w.vertex,
                room,
            });
        }
        // two bends that still overlap on their segment: both shrink
        for k in 1..n.saturating_sub(2) {
            let (ta, tb) = (
                bends[k].as_ref().map_or(0.0, |b| b.t),
                bends[k + 1].as_ref().map_or(0.0, |b| b.t),
            );
            if ta + tb > seg[k] + 1e-9 {
                let f = seg[k] / (ta + tb);
                for b in bends[k..=k + 1].iter_mut().flatten() {
                    b.t *= f;
                    b.r *= f;
                }
            }
        }
        let mut s = 0.0;
        let mut start = pts[0];
        for i in 1..n {
            let u = (pts[i] - pts[i - 1]).normalize();
            let end = match &bends[i] {
                Some(b) if i < n - 1 => pts[i] - u * b.t,
                _ => pts[i],
            };
            let l = start.distance(end);
            if l > 1e-9 {
                pieces.push(Piece::Line {
                    a: start,
                    u,
                    from: s,
                    to: s + l,
                });
                s += l;
            }
            if i == n - 1 {
                break;
            }
            let Some(b) = &bends[i] else {
                start = pts[i];
                continue;
            };
            let u2 = (pts[i + 1] - pts[i]).normalize();
            if b.r <= 0.0 {
                sharp.push((s, i));
                curves.push(Curve {
                    vertex: b.vertex,
                    set: b.set,
                    radius: 0.0,
                    axis_radius: 0.0,
                    widen_left: b.left,
                    angle: b.angle,
                    left: b.left,
                    from: s,
                    to: s,
                    lane: Widening::Large,
                    widening: 0.0,
                    reached: 0.0,
                    room: None,
                });
                start = pts[i];
                continue;
            }
            let sign = if b.left { 1.0 } else { -1.0 };
            let c = end + u.perp() * sign * b.r;
            let a0 = (end - c).to_angle();
            let len = b.r * b.angle.to_radians();
            pieces.push(Piece::Arc {
                c,
                r: b.r,
                start: a0,
                sign,
                from: s,
                to: s + len,
            });
            // a line left of the axis is outside a left turn: the axis's
            // radius is smaller by the shift
            let axis_radius = b.r - sign * shift;
            let lane = if self.kind.is_road() {
                lane_widening(self.lane, axis_radius)
            } else {
                Widening::Large
            };
            let w = match (self.widening, lane) {
                (true, Widening::Lane { value, .. }) => value * f64::from(self.lanes.max(1)),
                _ => 0.0,
            };
            // the widening on the inside, unless that edge is the one
            // drawn along (a parcel's line): then the outside
            let widen_left = match (self.along, b.left) {
                (Along::LeftEdge, true) => false,
                (Along::RightEdge, false) => true,
                (_, left) => left,
            };
            curves.push(Curve {
                vertex: b.vertex,
                set: b.set,
                radius: b.r,
                axis_radius,
                widen_left,
                angle: b.angle,
                left: b.left,
                from: s,
                to: s + len,
                lane,
                widening: w,
                reached: 0.0,
                room: b.room,
            });
            s += len;
            start = pts[i] + u2 * b.t;
        }
        // how much of each widening its curve's middle reaches
        let ramp = self.ramp();
        for c in &mut curves {
            if c.widening > 0.0 {
                c.reached = ramp_at(c, ramp, (c.from + c.to) / 2.0);
            }
        }
        (pieces, curves, sharp)
    }

    /// The length a widening is ramped over: L = vn metres (7.6.5, a
    /// transition turning about the axis).
    pub fn ramp(&self) -> f64 {
        f64::from(self.speed.max(1))
    }

    /// Its bends.
    pub fn curves(&self) -> Vec<Curve> {
        self.layout().1
    }

    /// The axis's length, m.
    pub fn length(&self) -> f64 {
        self.layout().0.last().map_or(0.0, |p: &Piece| p.range().1)
    }

    /// The axis as points along it (the arcs in steps), for drawing it.
    pub fn axis_points(&self) -> Vec<DVec2> {
        let (dl, dr) = self.offsets();
        let shift = (dl - dr) / 2.0;
        self.samples()
            .into_iter()
            .map(|x| x.p + x.n * shift)
            .collect()
    }

    /// The point and left normal at `s` along the line drawn along.
    pub fn at(&self, s: f64) -> Option<(DVec2, DVec2)> {
        let (pieces, ..) = self.layout();
        let p = pieces
            .iter()
            .find(|p| {
                let (a, b) = p.range();
                s >= a - 1e-9 && s <= b + 1e-9
            })
            .or(pieces.last())?;
        Some(p.at(s))
    }

    /// Points along the axis where its edges are worked out, each with
    /// the left normal (scaled at a sharp bend so that an offset along it
    /// lands on both edges' corner) and the widening each side.
    fn samples(&self) -> Vec<Sample> {
        let (pieces, curves, sharp) = self.layout();
        let ramp = self.ramp();
        let mut out: Vec<Sample> = vec![];
        let widen = |s: f64| {
            let (mut l, mut r) = (0.0_f64, 0.0_f64);
            for c in &curves {
                if c.widening <= 0.0 {
                    continue;
                }
                let w = c.widening * ramp_at(c, ramp, s);
                if c.widen_left {
                    l = l.max(w);
                } else {
                    r = r.max(w);
                }
            }
            (l, r)
        };
        for p in &pieces {
            let (a, b) = p.range();
            let mut at: Vec<f64> = vec![a, b];
            if let Piece::Arc { r, .. } = p {
                let step = (r * 2f64.to_radians()).max(0.05);
                let k = ((b - a) / step).ceil() as usize;
                for i in 1..k {
                    at.push(a + (b - a) * i as f64 / k as f64);
                }
            }
            for c in &curves {
                if c.widening > 0.0 {
                    for x in [
                        c.from - ramp / 2.0,
                        c.from + ramp / 2.0,
                        c.to - ramp / 2.0,
                        c.to + ramp / 2.0,
                        (c.from + c.to) / 2.0,
                    ] {
                        if x > a + 1e-6 && x < b - 1e-6 {
                            at.push(x);
                        }
                    }
                }
            }
            at.sort_by(|x, y| x.total_cmp(y));
            at.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
            for s in at {
                let (q, n) = p.at(s);
                // a sharp bend here: the corner of both edges instead
                if let Some((_, i)) = sharp.iter().find(|(x, _)| (*x - s).abs() < 1e-9) {
                    let _ = i;
                    // the same corner again, as the next piece starts
                    if out
                        .last()
                        .is_some_and(|o: &Sample| o.sharp && o.p.distance(q) < 1e-6)
                    {
                        continue;
                    }
                    let pts = &self.axis_dedup();
                    if let Some(j) = pts.iter().position(|v| v.distance(q) < 1e-6) {
                        if j > 0 && j + 1 < pts.len() {
                            let n1 = (pts[j] - pts[j - 1]).normalize().perp();
                            let n2 = (pts[j + 1] - pts[j]).normalize().perp();
                            let m = (n1 + n2).normalize_or_zero();
                            let cos = m.dot(n1).max(0.2);
                            let (l, r) = widen(s);
                            out.push(Sample {
                                s,
                                p: q,
                                n: m / cos,
                                left: l,
                                right: r,
                                sharp: true,
                            });
                            continue;
                        }
                    }
                }
                if out
                    .last()
                    .is_some_and(|o: &Sample| o.p.distance(q) < 1e-6 && !o.sharp)
                {
                    continue;
                }
                let (l, r) = widen(s);
                out.push(Sample {
                    s,
                    p: q,
                    n,
                    left: l,
                    right: r,
                    sharp: false,
                });
            }
        }
        out
    }

    fn axis_dedup(&self) -> Vec<DVec2> {
        let mut v: Vec<DVec2> = vec![];
        for p in self.line() {
            if v.last().is_none_or(|q| q.distance(*p) > 1e-6) {
                v.push(*p);
            }
        }
        v
    }

    /// Its left and right edges, from the axis's start to its end.
    pub fn edges(&self) -> [Vec<DVec2>; 2] {
        let (dl, dr) = self.offsets();
        let s = self.samples();
        [
            s.iter().map(|x| x.p + x.n * (dl + x.left)).collect(),
            s.iter().map(|x| x.p - x.n * (dr + x.right)).collect(),
        ]
    }

    /// The outline of the area it paves: its left edge along, its right
    /// edge back; empty for an axis of less than two points.
    pub fn outline(&self) -> Vec<DVec2> {
        let [l, mut r] = self.edges();
        if l.len() < 2 {
            return vec![];
        }
        r.reverse();
        let mut out = l;
        out.extend(r);
        out
    }

    /// The line `extra` beyond its left (or right) edge, its widening
    /// included, from `s0` to `s1` along the line drawn along (none: to
    /// its end): where a footpath beside it lies.
    pub fn edge_line(&self, left: bool, extra: f64, s0: f64, s1: Option<f64>) -> Vec<DVec2> {
        let pts = self.edge_points(left, extra);
        let Some(last) = pts.last().map(|x| x.0) else {
            return vec![];
        };
        let s1 = s1.unwrap_or(last).min(last);
        let s0 = s0.max(0.0);
        if s1 - s0 < 1e-6 {
            return vec![];
        }
        let at = |s: f64| -> DVec2 {
            for w in pts.windows(2) {
                let ((sa, a), (sb, b)) = (w[0], w[1]);
                if s >= sa - 1e-9 && s <= sb + 1e-9 {
                    let t = if sb - sa > 1e-9 {
                        (s - sa) / (sb - sa)
                    } else {
                        0.0
                    };
                    return a.lerp(b, t);
                }
            }
            pts.last().map_or(DVec2::ZERO, |x| x.1)
        };
        let mut out = vec![at(s0)];
        for (s, p) in &pts {
            if *s > s0 + 1e-6 && *s < s1 - 1e-6 {
                out.push(*p);
            }
        }
        out.push(at(s1));
        out
    }

    /// The points of the line `extra` beyond its left or right edge, each
    /// with where it is along the line drawn along.
    fn edge_points(&self, left: bool, extra: f64) -> Vec<(f64, DVec2)> {
        let (dl, dr) = self.offsets();
        self.samples()
            .iter()
            .map(|x| {
                (
                    x.s,
                    if left {
                        x.p + x.n * (dl + x.left + extra)
                    } else {
                        x.p - x.n * (dr + x.right + extra)
                    },
                )
            })
            .collect()
    }

    /// Where along the line drawn along `q` is, by the nearest point of
    /// the line `extra` beyond its left or right edge, m.
    pub fn station(&self, left: bool, extra: f64, q: DVec2) -> f64 {
        let pts = self.edge_points(left, extra);
        let mut best = (f64::MAX, 0.0);
        for w in pts.windows(2) {
            let ((sa, a), (sb, b)) = (w[0], w[1]);
            let ab = b - a;
            let t = if ab.length_squared() > 1e-12 {
                ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = q.distance(a + ab * t);
            if d < best.0 {
                best = (d, sa + (sb - sa) * t);
            }
        }
        best.1
    }

    /// Lay the bends at points `v` and `v + 1` as one: their point where
    /// the lines before and after them meet, the larger radius of the
    /// two (George 2026-12-18: two bends too close to take their radii).
    /// Whether it could.
    pub fn merge_bends(&mut self, v: usize) -> bool {
        if v == 0 || v + 2 >= self.axis.len() {
            return false;
        }
        let (a, b, c, d) = (
            self.axis[v - 1],
            self.axis[v],
            self.axis[v + 1],
            self.axis[v + 2],
        );
        let u1 = (b - a).normalize_or_zero();
        let u2 = (c - d).normalize_or_zero();
        let den = u1.perp_dot(u2);
        if den.abs() < 1e-6 {
            return false;
        }
        // b + u1 t = c + u2 k
        let t = (c - b).perp_dot(u2) / den;
        let k = (c - b).perp_dot(u1) / den;
        if t < -1e-9 || k < -1e-9 {
            return false;
        }
        let p = b + u1 * t;
        self.fit_radii();
        let r = self.radii[v].max(self.radii[v + 1]);
        self.axis.splice(v..=v + 1, [p]);
        self.radii.splice(v..=v + 1, [r]);
        true
    }

    /// Keep a radius for every point of the axis (new points get the
    /// default of its kind).
    pub fn fit_radii(&mut self) {
        let r = match self.kind {
            RoadKind::Road => min_radius(self.speed).unwrap_or(0.0),
            _ => 0.0,
        };
        self.radii.resize(self.axis.len(), r);
    }
}

#[derive(Clone, Copy, Debug)]
struct Sample {
    /// Where along the line drawn along, m.
    s: f64,
    p: DVec2,
    n: DVec2,
    left: f64,
    right: f64,
    sharp: bool,
}

/// The share of curve `c`'s widening at `s`: ramped up over `ramp` from
/// half of it before the curve, down the same way after (TP 73 6101
/// 7.3.2.3 linearly; návrh STN 73 6110 7.10.3 half in the straight).
fn ramp_at(c: &Curve, ramp: f64, s: f64) -> f64 {
    if ramp <= 0.0 {
        return if s >= c.from && s <= c.to { 1.0 } else { 0.0 };
    }
    let up = (s - (c.from - ramp / 2.0)) / ramp;
    let down = ((c.to + ramp / 2.0) - s) / ramp;
    up.min(down).clamp(0.0, 1.0)
}

/// How a check came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Complies,
    Fails,
    /// For information: what the source says, or a value outside it.
    Info,
}

/// A check of a road against a source.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub verdict: Verdict,
    pub what: String,
    pub need: String,
    pub have: String,
    pub source: &'static str,
}

fn m(v: f64) -> String {
    format!("{v:.2} m").replace('.', ",")
}

fn check(verdict: Verdict, what: &str, need: String, have: String, source: &'static str) -> Check {
    Check {
        verdict,
        what: crate::words::tr(what),
        need,
        have,
        source,
    }
}

const DRAFT: &str = "návrh STN 73 6110";

/// The road checked against the sources: its width, each bend's radius,
/// widening and inner kerb radius, its kerbs, and for fire vehicles its
/// width by § 82 (3).
pub fn checks(road: &Road) -> Vec<Check> {
    use crate::words::tr;
    let mut out = vec![];
    let b = road.total_width();
    let ok = |c: bool| if c { Verdict::Complies } else { Verdict::Fails };
    match road.kind {
        RoadKind::Road => {
            if road.lanes <= 1 {
                // a public one-lane road (tab. 43); a drive on the plot
                // may be narrower, so for information
                out.push(check(
                    if b + 1e-9 >= MOK.0 {
                        Verdict::Complies
                    } else {
                        Verdict::Info
                    },
                    "Width of a one-lane road",
                    format!(
                        "MOK {} ({} a = {}, e = {})",
                        m(MOK.0),
                        tr("public one-lane two-way road with passing places:"),
                        m(MOK.1),
                        m(MOK.2)
                    ),
                    m(b),
                    "návrh STN 73 6110, tab. 43",
                ));
            } else {
                out.push(check(
                    ok(b + 1e-9 >= TWO_LANE_MIN),
                    "Width of a two-lane access road",
                    format!("{} {}", tr("at least"), m(TWO_LANE_MIN)),
                    m(b),
                    "návrh STN 73 6110, 8.6.9, tab. 45",
                ));
            }
        }
        RoadKind::Footpath => {
            out.push(check(
                ok(b + 1e-9 >= FOOTPATH_MIN),
                "Free width of a footpath",
                format!(
                    "{} {} ({} {})",
                    tr("at least"),
                    m(FOOTPATH_MIN),
                    tr("a pedestrian's strip"),
                    m(PEDESTRIAN_STRIP)
                ),
                m(b),
                "návrh STN 73 6110, 11.3.1, 11.3.3",
            ));
        }
        RoadKind::SharedPath => {
            out.push(check(
                ok(b + 1e-9 >= SHARED_MIN),
                "Width of a footpath shared with cyclists",
                format!(
                    "{}; {}",
                    tr("2,50 to 3,00 m up to 70 pedestrians and cyclists an hour"),
                    tr("3,00 to 4,00 m up to 100, 4,00 m up to 150")
                ),
                m(b),
                "návrh STN 73 6110, tab. 52",
            ));
        }
    }
    if !road.kind.is_road() {
        out.push(check(
            Verdict::Info,
            "Footpath",
            tr("cross fall 2 %, towards the kerb; clear height 2,50 m; 0,25 m from an obstacle, 0,50 m from a wall, 0,50 m safety clearance to the kerb's edge"),
            String::new(),
            "návrh STN 73 6110, 7.7.6, 11.3",
        ));
        if let Some(bs) = &road.beside {
            out.extend(beside_checks(road, bs));
        }
    }
    let rmin = road
        .kind
        .is_road()
        .then(|| min_radius(road.speed))
        .flatten();
    for c in road.curves() {
        let at = format!("{} {}", tr("Bend at point"), c.vertex + 1);
        if c.radius <= 0.0 {
            if road.kind.is_road() {
                out.push(check(
                    Verdict::Fails,
                    &at,
                    tr("a radius in the bend"),
                    format!("{} {:.0}°", tr("sharp, turning"), c.angle),
                    DRAFT,
                ));
            }
            continue;
        }
        if c.radius + 1e-6 < c.set {
            let mut have = format!(
                "R = {} ({})",
                m(c.radius),
                tr("less: the set radius does not fit between the neighbouring points")
            );
            if let Some(room) = c.room {
                have.push_str(&format!(
                    ". {} {} {} {} {} {}, {} {}{}",
                    tr("From point"),
                    room.a + 1,
                    tr("to point"),
                    room.b + 1,
                    tr("there are"),
                    m(room.have),
                    tr("the arcs need"),
                    m(room.need),
                    if room.shared {
                        format!(
                            ". {} {} {} {} {}",
                            tr("Move the points apart, set smaller radii, or lay the bends at points"),
                            room.a + 1,
                            tr("and"),
                            room.b + 1,
                            tr("as one arc (button below)")
                        )
                    } else {
                        format!(". {}", tr("Move the point further, or set a smaller radius"))
                    }
                ));
            }
            out.push(check(
                Verdict::Info,
                &at,
                format!("R = {}", m(c.set)),
                have,
                DRAFT,
            ));
        }
        if let Some(rmin) = rmin {
            out.push(check(
                ok(c.axis_radius + 1e-6 >= rmin),
                &format!("{at} – {}", tr("radius")),
                format!(
                    "{} R = {} {} vn = {} km/h ({})",
                    tr("at least"),
                    m(rmin),
                    tr("at"),
                    road.speed,
                    tr("with a superelevation of 7 %")
                ),
                format!("R = {} ({})", m(c.axis_radius), tr("in the axis")),
                "návrh STN 73 6110, tab. 15",
            ));
        }
        if !road.kind.is_road() {
            continue;
        }
        // the widening
        let what = format!("{at} – {}", tr("widening in the curve"));
        match c.lane {
            Widening::Lane {
                value,
                row,
                radius,
                tp,
            } => {
                let need = format!(
                    "{} {} {} a = {}, R {} {}: {} × {} = {}",
                    m(value),
                    tr("a lane"),
                    tr("of width"),
                    m(row),
                    tr("tabulated"),
                    m(radius),
                    road.lanes.max(1),
                    m(value),
                    m(value * f64::from(road.lanes.max(1)))
                );
                let source = if tp {
                    "TP 73 6110, tab. 30"
                } else {
                    "návrh STN 73 6110, tab. 50"
                };
                if !road.widening {
                    out.push(check(
                        if value > 0.0 {
                            Verdict::Fails
                        } else {
                            Verdict::Complies
                        },
                        &what,
                        need,
                        tr("widening switched off"),
                        source,
                    ));
                } else {
                    let full = c.reached >= 1.0 - 1e-6;
                    out.push(check(
                        if full || value <= 0.0 {
                            Verdict::Complies
                        } else {
                            Verdict::Info
                        },
                        &what,
                        need,
                        if full || value <= 0.0 {
                            format!(
                                "{} {}, {} L = vn = {:.0} m",
                                m(c.widening),
                                tr(if c.widen_left == c.left {
                                    "on the inside of the curve"
                                } else {
                                    "on the outside of the curve: its inner edge is the line drawn along"
                                }),
                                tr("ramped linearly over"),
                                road.ramp()
                            )
                        } else {
                            format!(
                                "{} {} {} ({})",
                                tr("only"),
                                m(c.widening * c.reached),
                                tr("in the middle of the curve"),
                                tr("the curve is shorter than the ramps")
                            )
                        },
                        source,
                    ));
                }
            }
            Widening::Large => {}
            Widening::Small => out.push(check(
                Verdict::Fails,
                &what,
                tr("a radius of at least 10 m (the smallest the tables give)"),
                format!("R = {} ({})", m(c.axis_radius), tr("in the axis")),
                "TP 73 6110, tab. 30",
            )),
            Widening::Wide => out.push(check(
                Verdict::Info,
                &what,
                tr("a lane wider than 3,25 m widens by STN 73 6102, which we do not have"),
                format!("a = {}", m(road.lane)),
                "návrh STN 73 6110, 8.7.4",
            )),
        }
        // the inner kerb's radius
        let inner = c.axis_radius
            - b / 2.0
            - if c.widen_left == c.left {
                c.widening * c.reached.min(1.0)
            } else {
                0.0
            };
        match min_kerb_radius(c.angle, road.vehicle) {
            Some(min) => out.push(check(
                ok(inner + 1e-6 >= min),
                &format!("{at} – {}", tr("inner kerb radius")),
                format!(
                    "{} {} ({:.0}°, {})",
                    tr("at least"),
                    m(min),
                    c.angle,
                    tr(road.vehicle.label()).to_lowercase()
                ),
                m(inner),
                "návrh STN 73 6110, tab. 60",
            )),
            None => out.push(check(
                Verdict::Info,
                &format!("{at} – {}", tr("inner kerb radius")),
                tr("tab. 60 goes to a turn of 150°"),
                format!("{:.0}°, {}", c.angle, m(inner)),
                "návrh STN 73 6110, tab. 60",
            )),
        }
    }
    // kerbs
    for (i, h) in road.kerbs.iter().enumerate() {
        let Some(h) = *h else {
            continue;
        };
        let side = tr(if i == 0 {
            "Kerb on the left"
        } else {
            "Kerb on the right"
        });
        let mm = format!("{:.0} mm", h * 1000.0);
        if road.kind.is_road() {
            let (v, form) = if h > 0.20 + 1e-9 {
                (Verdict::Fails, tr("higher than the 20 cm tab. 59 allows"))
            } else if h >= 0.10 - 1e-9 {
                (
                    Verdict::Info,
                    tr("high kerb 10–14 cm (max. 20 cm): four-lane and main roads MZ"),
                )
            } else if h >= 0.08 - 1e-9 {
                (
                    Verdict::Info,
                    tr("high kerb 8–12 cm: two-lane main roads MZ2, MZ3"),
                )
            } else if h > 0.06 + 1e-9 {
                (Verdict::Info, tr("between the heights tab. 59 gives"))
            } else if h >= 0.04 - 1e-9 {
                (
                    Verdict::Info,
                    tr("half-high kerb 4–6 cm: two-lane local roads MO"),
                )
            } else {
                (
                    Verdict::Info,
                    tr("low kerb under 4 cm: local roads of little traffic, access roads, lowered at crossings"),
                )
            };
            out.push(check(v, &side, form, mm, "návrh STN 73 6110, tab. 59"));
        } else {
            out.push(check(
                if (0.08 - 1e-9..=0.15 + 1e-9).contains(&h) {
                    Verdict::Complies
                } else {
                    Verdict::Info
                },
                &side,
                tr("a raised footpath 0,08 to 0,15 m above the carriageway; at crossings and drives lowered to at most 20 mm, ramped at most 1 : 8 (1 : 12 where people of reduced mobility gather)"),
                mm,
                "návrh STN 73 6110, 11.3.6, 11.3.7",
            ));
        }
    }
    if road.is_fire_access() {
        out.push(check(
            ok(b + 1e-9 >= FIRE_WIDTH),
            "Access road for fire vehicles",
            format!(
                "{} {}, {}",
                tr("a free width of at least"),
                m(FIRE_WIDTH),
                tr("80 kN on one axle")
            ),
            m(b),
            "vyhl. 94/2004 § 82 ods. 3",
        ));
    }
    out
}

/// A green strip (bočný deliaci pás) at least this wide parts a
/// pedestrians' band from the road (8.14.1).
pub const SIDE_STRIP_MIN: f64 = 1.00;
/// The safety clearance between a footpath and the kerb's edge, where no
/// side strip parts them (8.14.1, tab. 21 "oj").
pub const SAFETY: f64 = 0.50;

/// A footpath beside a road: the strip between them, or its safety
/// clearance (8.14.1, 8.14.2, tab. 21, 11.2.5).
fn beside_checks(road: &Road, bs: &Beside) -> Vec<Check> {
    use crate::words::tr;
    let mut out = vec![];
    let b = road.total_width();
    if bs.gap + 1e-9 >= SIDE_STRIP_MIN {
        out.push(check(
            Verdict::Complies,
            "Green strip between road and footpath",
            format!(
                "{} {} ({}); {}",
                tr("a side strip at least"),
                m(SIDE_STRIP_MIN),
                tr("a hedge 2,00 m"),
                tr("tab. 21 gives at least 1,50 m in the side space; edged at least 3 cm high, 3 cm lower where the footpath's rain waters it")
            ),
            m(bs.gap),
            "návrh STN 73 6110, 8.14.1, tab. 21, 11.2.5",
        ));
        out.push(check(
            if b + 1e-9 >= FOOTPATH_MIN {
                Verdict::Complies
            } else {
                Verdict::Fails
            },
            "Pedestrians' band beside the road",
            format!(
                "{} {} ({})",
                tr("at least"),
                m(FOOTPATH_MIN),
                tr("+ 0,25 m from a building")
            ),
            m(b),
            "návrh STN 73 6110, 8.14.2",
        ));
    } else {
        // no side strip: the safety clearance lies in the footpath
        let need = FOOTPATH_MIN + SAFETY;
        out.push(check(
            if b + 1e-9 >= need {
                Verdict::Complies
            } else {
                Verdict::Fails
            },
            "Pedestrians' band beside the road",
            format!(
                "{} {} + {} {} = {} ({}; {})",
                tr("at least"),
                m(FOOTPATH_MIN),
                m(SAFETY),
                tr("safety clearance to the kerb"),
                m(need),
                tr("+ 0,25 m from a building"),
                tr("no clearance needed by an MO1 road among family houses with few pedestrians")
            ),
            if bs.gap > 1e-9 {
                format!(
                    "{} ({} {} {})",
                    m(b),
                    tr("the strip of"),
                    m(bs.gap),
                    tr("is narrower than a side strip")
                )
            } else {
                m(b)
            },
            "návrh STN 73 6110, 8.14.1, 8.14.2, tab. 21",
        ));
    }
    out
}

/// A road's footpaths (návrh STN 73 6110, 1.1, 11.2.4) and its drainage
/// strip by raised kerbs (12.3): `sides` whether a footpath lies on its
/// left and right.
pub fn side_checks(road: &Road, sides: [bool; 2]) -> Vec<Check> {
    use crate::words::tr;
    let mut out = vec![];
    if !road.kind.is_road() {
        return out;
    }
    let yes = |b: bool| tr(if b { "yes" } else { "no" });
    let have = format!(
        "{} {}, {} {}",
        tr("left"),
        yes(sides[0]),
        tr("right"),
        yes(sides[1])
    );
    let rule = tr("in a built-up area on both sides of a local road (a new one not on one side only); none where nothing is built and no pedestrians are expected");
    match road.place {
        None => out.push(check(
            Verdict::Info,
            "Footpaths",
            format!("{rule}. {}", tr("Choose where the road is.")),
            have,
            "návrh STN 73 6110, 11.2.4",
        )),
        Some(Place::BuiltUp) => out.push(check(
            if sides[0] && sides[1] {
                Verdict::Complies
            } else {
                Verdict::Fails
            },
            "Footpaths",
            rule,
            have,
            "návrh STN 73 6110, 11.2.4, 5.1.4",
        )),
        Some(Place::Open) => out.push(check(
            Verdict::Complies,
            "Footpaths",
            tr("none needed where nothing is built and no pedestrians are expected"),
            have,
            "návrh STN 73 6110, 11.2.4",
        )),
        Some(Place::Private) => out.push(check(
            Verdict::Info,
            "Footpaths",
            tr("the draft is for local roads (MC) in towns and villages; it asks no footpath of a private access road"),
            have,
            "návrh STN 73 6110, 1.1",
        )),
    }
    // a raised kerb has a drainage strip 0,50 m along it
    if road.kerbs.iter().any(|k| k.is_some()) {
        out.push(check(
            if road.edge + 1e-9 >= 0.50 {
                Verdict::Complies
            } else {
                Verdict::Fails
            },
            "Drainage strip along the kerb",
            format!(
                "{} 0,50 m ({})",
                tr("at least"),
                tr("the edge strip e is the drainage strip; its cross fall towards the kerb, at most 6 %")
            ),
            format!("e = {}", m(road.edge)),
            "návrh STN 73 6110, 12.3, 12.5",
        ));
    }
    out
}

/// The build-up a new road or footpath starts with: TP 01/2014 list D
/// (TDZ V and VI: access, service and local roads, car parks), a
/// footpath list I (no vehicles).
pub fn default_buildup(kind: RoadKind) -> &'static crate::paving::Buildup {
    let want = match kind {
        RoadKind::Road => "– D:",
        _ => "– I:",
    };
    crate::paving::BUILDUPS
        .iter()
        .find(|b| b.name.contains(want))
        .unwrap_or(&crate::paving::BUILDUPS[0])
}

/// A hard landscape area laid from `road` on `level`, with its default
/// build-up; none for an axis of less than two points.
pub fn area(level: crate::ElementId, mut road: Road) -> Option<crate::site::Site> {
    use crate::site::{Pattern, Site, SiteForm};
    road.fit_radii();
    let outline = road.outline();
    if outline.len() < 3 {
        return None;
    }
    let b = default_buildup(road.kind);
    let pattern = if b.joints {
        Pattern::Units {
            size: DVec2::new(0.2, 0.1),
            stagger: true,
            angle: 90.0,
        }
    } else {
        Pattern::None
    };
    let mut s = Site::area(level, outline, b.thickness(), pattern);
    if let SiteForm::Area {
        layers,
        buildup,
        road: r,
        ..
    } = &mut s.form
    {
        *layers = b.layers();
        *buildup = b.name.into();
        *r = Some(road);
    }
    Some(s)
}

/// The road of an element's area.
pub fn road_of(model: &crate::Model, id: crate::ElementId) -> Option<&Road> {
    match model.get(id).map(|e| &e.kind) {
        Some(crate::ElementKind::Site(s)) => match &s.form {
            crate::site::SiteForm::Area { road: Some(r), .. } => Some(r),
            _ => None,
        },
        _ => None,
    }
}

/// Whether footpaths lie beside road `id` on its left and its right.
pub fn footpaths_beside(model: &crate::Model, id: crate::ElementId) -> [bool; 2] {
    let mut out = [false, false];
    for e in model.iter() {
        if let crate::ElementKind::Site(s) = &e.kind {
            if let crate::site::SiteForm::Area { road: Some(r), .. } = &s.form {
                if let Some(b) = r.beside.as_ref().filter(|b| b.road == id) {
                    out[usize::from(!b.left)] = true;
                }
            }
        }
    }
    out
}

/// A footpath `width` wide beside road `id` on its left (or right) along
/// its whole length, `gap` off its edge: its area, laid from the road.
pub fn footpath_beside(
    model: &crate::Model,
    id: crate::ElementId,
    left: bool,
    gap: f64,
    width: f64,
) -> Option<crate::site::Site> {
    let host = road_of(model, id)?;
    let level = match model.get(id).map(|e| &e.kind) {
        Some(crate::ElementKind::Site(s)) => s.level,
        _ => return None,
    };
    let line = host.edge_line(left, gap, 0.0, None);
    if line.len() < 2 {
        return None;
    }
    let mut r = Road::new(RoadKind::Footpath, vec![line[0], line[line.len() - 1]]);
    r.width = width;
    r.along = if left {
        Along::RightEdge
    } else {
        Along::LeftEdge
    };
    // the kerb on the road's side
    r.kerbs[usize::from(left)] = Some(0.12);
    r.beside = Some(Box::new(Beside {
        road: id,
        left,
        gap,
        from: 0.0,
        to: None,
        line,
    }));
    area(level, r)
}

/// Lay footpath `r` along its road `host` again: where it starts and ends
/// along it (from its end points, where they were dragged off its line),
/// then its line.
fn lay_beside(r: &mut Road, host: &Road, grips_moved: bool) {
    let Some(b) = r.beside.as_mut() else {
        return;
    };
    let len = host.length();
    if grips_moved && r.axis.len() >= 2 {
        let a = host.station(b.left, b.gap, r.axis[0]);
        let z = host.station(b.left, b.gap, r.axis[r.axis.len() - 1]);
        let (a, z) = if a <= z { (a, z) } else { (z, a) };
        // a grip let go near the road's end keeps to the end
        b.from = if a < 0.3 { 0.0 } else { a };
        b.to = if z > len - 0.3 { None } else { Some(z) };
    }
    b.line = host.edge_line(b.left, b.gap, b.from, b.to);
    if let (Some(a), Some(z)) = (b.line.first(), b.line.last()) {
        r.axis = vec![*a, *z];
    }
    r.radii = vec![0.0; r.axis.len()];
    r.along = if b.left {
        Along::RightEdge
    } else {
        Along::LeftEdge
    };
}

/// After an edit: every road's area laid out again from its axis, and the
/// footpaths beside a road edited (or edited themselves) along it again.
pub fn settle(model: &crate::Model, tx: &crate::Transaction) -> crate::Transaction {
    use crate::site::SiteForm;
    use std::collections::{HashMap, HashSet};
    let mut out = crate::Transaction::new(tx.label.clone());
    let mut edited: HashSet<crate::ElementId> = HashSet::new();
    let mut laid: HashMap<crate::ElementId, Road> = HashMap::new();
    let push = |out: &mut crate::Transaction, now: &crate::Element, road: Road| {
        let crate::ElementKind::Site(s) = &now.kind else {
            return;
        };
        let SiteForm::Area {
            boundary, road: r, ..
        } = &s.form
        else {
            return;
        };
        let mut outline = road.outline();
        if outline.len() < 3 {
            return;
        }
        crate::site::make_ccw(&mut outline);
        if *boundary == outline && r.as_ref() == Some(&road) {
            return;
        }
        let mut after = now.clone();
        if let crate::ElementKind::Site(s) = &mut after.kind {
            if let SiteForm::Area {
                boundary, road: r, ..
            } = &mut s.form
            {
                *boundary = outline;
                *r = Some(road);
            }
        }
        out.ops.push(crate::Op::Replace {
            before: now.clone(),
            after,
        });
    };
    for op in &tx.ops {
        let e = match op {
            crate::Op::Insert(e) | crate::Op::Replace { after: e, .. } => e,
            crate::Op::Remove(_) => continue,
        };
        let Some(now) = model.get(e.id) else {
            continue;
        };
        let Some(road) = road_of(model, e.id) else {
            continue;
        };
        edited.insert(e.id);
        if road.beside.is_some() {
            continue;
        }
        let mut road = road.clone();
        road.fit_radii();
        laid.insert(e.id, road.clone());
        push(&mut out, now, road);
    }
    // the footpaths beside the roads edited, or edited themselves
    for e in model.iter() {
        let Some(r) = road_of(model, e.id) else {
            continue;
        };
        let Some(b) = &r.beside else {
            continue;
        };
        let own = edited.contains(&e.id);
        if !own && !edited.contains(&b.road) {
            continue;
        }
        let Some(host) = laid.get(&b.road).or_else(|| road_of(model, b.road)) else {
            continue;
        };
        let mut road = r.clone();
        let moved = own
            && match (b.line.first(), b.line.last(), r.axis.first(), r.axis.last()) {
                (Some(a), Some(z), Some(p), Some(q)) => {
                    a.distance(*p) > 1e-6 || z.distance(*q) > 1e-6
                }
                _ => true,
            };
        lay_beside(&mut road, host, moved);
        push(&mut out, e, road);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(poly: &[DVec2]) -> f64 {
        let n = poly.len();
        (0..n)
            .map(|i| poly[i].perp_dot(poly[(i + 1) % n]))
            .sum::<f64>()
            .abs()
            / 2.0
    }

    #[test]
    fn a_straight_road_is_its_width_wide() {
        let r = Road::new(RoadKind::Road, vec![DVec2::ZERO, DVec2::new(20.0, 0.0)]);
        assert!((r.total_width() - 3.75).abs() < 1e-9);
        let o = r.outline();
        assert_eq!(o.len(), 4);
        assert!((area(&o) - 20.0 * 3.75).abs() < 1e-9);
        assert!((r.length() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn the_tables_read_as_printed() {
        // tab. 50: 3,00 m at 50 m: 0,80; 2,75 at 25: 1,45
        assert_eq!(
            lane_widening(3.0, 50.0),
            Widening::Lane {
                value: 0.80,
                row: 3.0,
                radius: 50.0,
                tp: false
            }
        );
        // between 50 and 40: the row of 40 (the larger widening)
        assert!(
            matches!(lane_widening(2.75, 45.0), Widening::Lane { value, .. } if (value - 1.15).abs() < 1e-9)
        );
        // TP 73 6110 tab. 30 at 15 m
        assert!(
            matches!(lane_widening(3.25, 15.0), Widening::Lane { value, tp: true, .. } if (value - 1.25).abs() < 1e-9)
        );
        assert_eq!(lane_widening(3.0, 9.0), Widening::Small);
        assert_eq!(lane_widening(3.0, 300.0), Widening::Large);
        assert_eq!(lane_widening(3.5, 50.0), Widening::Wide);
        // tab. 60: 90° 7 / 12; 50° between 18 and 8: 14,67 → 15
        assert_eq!(min_kerb_radius(90.0, Vehicle::UpTo9), Some(7.0));
        assert_eq!(min_kerb_radius(90.0, Vehicle::Over9), Some(12.0));
        assert_eq!(min_kerb_radius(50.0, Vehicle::UpTo9), Some(15.0));
        assert_eq!(min_kerb_radius(20.0, Vehicle::UpTo9), Some(36.0));
        assert_eq!(min_kerb_radius(170.0, Vehicle::UpTo9), None);
    }

    #[test]
    fn a_bend_is_an_arc_widened_on_its_inside() {
        // a right angle turning left, radius 25 m
        let mut r = Road::new(
            RoadKind::Road,
            vec![DVec2::ZERO, DVec2::new(60.0, 0.0), DVec2::new(60.0, 60.0)],
        );
        r.radii = vec![0.0, 25.0, 0.0];
        let c = r.curves();
        assert_eq!(c.len(), 1);
        let c = c[0];
        assert!(c.left);
        assert!((c.radius - 25.0).abs() < 1e-9);
        assert!((c.angle - 90.0).abs() < 1e-9);
        // a 2,75 m lane at 25 m: 1,45 m, all reached (the arc is 39 m,
        // longer than the 30 m ramp)
        assert!((c.widening - 1.45).abs() < 1e-9);
        assert!((c.reached - 1.0).abs() < 1e-9);
        // the axis: 35 + 25·π/2 + 35
        let len = 35.0 + 25.0 * std::f64::consts::FRAC_PI_2 + 35.0;
        assert!((r.length() - len).abs() < 1e-9);
        // in the middle of the curve the left (inner) edge is 1,875 +
        // 1,45 from the axis, the right 1,875
        let (p, n) = r.at(len / 2.0).unwrap();
        let [l, rt] = r.edges();
        let near = |pts: &[DVec2], q: DVec2| {
            pts.iter()
                .map(|x| x.distance(q))
                .fold(f64::INFINITY, f64::min)
        };
        assert!(near(&l, p + n * (1.875 + 1.45)) < 1e-6);
        assert!(near(&rt, p - n * 1.875) < 1e-6);
        // the centre of the arc is at (35, 25): the axis 25 from it
        assert!((p.distance(DVec2::new(35.0, 25.0)) - 25.0).abs() < 1e-9);
        // far along the straights, no widening
        let (p0, n0) = r.at(0.0).unwrap();
        assert!(near(&l, p0 + n0 * 1.875) < 1e-6);
        let checks = checks(&r);
        // 25 m at 30 km/h complies; the inner kerb 25 − 1,875 − 1,45 =
        // 21,675 ≥ 7
        assert!(
            checks.iter().all(|c| c.verdict != Verdict::Fails),
            "{checks:#?}"
        );
    }

    #[test]
    fn a_radius_too_big_shrinks_to_fit_and_says_so() {
        let mut r = Road::new(
            RoadKind::Road,
            vec![DVec2::ZERO, DVec2::new(10.0, 0.0), DVec2::new(10.0, 10.0)],
        );
        r.radii = vec![0.0, 25.0, 0.0];
        let c = r.curves()[0];
        // the whole of each 10 m leg (the ends are no bends)
        assert!((c.radius - 10.0).abs() < 1e-9);
        let ch = checks(&r);
        assert!(ch
            .iter()
            .any(|c| c.verdict == Verdict::Fails && c.source.contains("tab. 15")));
        assert!(ch
            .iter()
            .any(|c| c.verdict == Verdict::Info && c.have.contains("10,00")));
    }

    #[test]
    fn a_footpath_has_sharp_corners_and_its_width() {
        let r = Road::new(
            RoadKind::Footpath,
            vec![DVec2::ZERO, DVec2::new(10.0, 0.0), DVec2::new(10.0, 10.0)],
        );
        let o = r.outline();
        // two strips 1,50 wide meeting square: 10·1,5 + 10·1,5 less the
        // overlap of the corner square counted twice
        let want = 2.0 * 10.0 * 1.5;
        assert!((area(&o) - want).abs() < 1e-6, "{}", area(&o));
        assert!(checks(&r)
            .iter()
            .any(|c| c.verdict == Verdict::Complies && c.source.contains("11.3.3")));
    }

    #[test]
    fn drawn_along_its_left_edge_that_edge_stays_on_the_line() {
        // along a parcel's line, turning left round its corner
        let mut r = Road::new(
            RoadKind::Road,
            vec![DVec2::ZERO, DVec2::new(60.0, 0.0), DVec2::new(60.0, 60.0)],
        );
        r.radii = vec![0.0, 25.0, 0.0];
        r.along = Along::LeftEdge;
        let c = r.curves()[0];
        // the axis is 1,875 right of the edge: outside the left turn
        assert!((c.axis_radius - 26.875).abs() < 1e-9);
        // widening goes outside: the left edge keeps to the line
        assert!(!c.widen_left);
        let [l, rt] = r.edges();
        let (p, _) = r.at(0.0).unwrap();
        assert!(l[0].distance(p) < 1e-9);
        for q in &l {
            // every point of the left edge on the polyline's rounding:
            // on y = 0, x = 60 or the arc of radius 25 about (35, 25)
            let on = q.y.abs() < 1e-6
                || (q.x - 60.0).abs() < 1e-6
                || (q.distance(DVec2::new(35.0, 25.0)) - 25.0).abs() < 1e-6;
            assert!(on, "{q}");
        }
        // the right edge in mid-curve: 3,75 + 1,45 from the line
        let len = r.length();
        let (pm, nm) = r.at(len / 2.0).unwrap();
        let d = rt
            .iter()
            .map(|x| x.distance(pm - nm * (3.75 + 1.45)))
            .fold(f64::INFINITY, f64::min);
        assert!(d < 1e-6, "{d}");
    }

    #[test]
    fn every_build_up_makes_a_valid_area() {
        for kind in RoadKind::ALL {
            let r = Road::new(kind, vec![DVec2::ZERO, DVec2::new(20.0, 0.0)]);
            let s = super::area(crate::ElementId::new(), r).unwrap();
            assert!(s.validate().is_ok(), "{kind:?}: {:?}", s.validate());
        }
        for b in &crate::paving::BUILDUPS {
            let mut s = super::area(
                crate::ElementId::new(),
                Road::new(RoadKind::Road, vec![DVec2::ZERO, DVec2::new(5.0, 0.0)]),
            )
            .unwrap();
            if let crate::site::SiteForm::Area { layers, .. } = &mut s.form {
                *layers = b.layers();
            }
            assert!(s.validate().is_ok(), "{}", b.name);
        }
    }

    #[test]
    fn moving_a_point_of_its_axis_lays_its_area_again() {
        use crate::{Document, Element, ElementKind, Level, Transaction};
        let l = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = l.id;
        let mut doc = Document::new();
        doc.commit(Transaction::new("l").insert(l)).unwrap();
        let s = super::area(
            lid,
            Road::new(RoadKind::Road, vec![DVec2::ZERO, DVec2::new(20.0, 0.0)]),
        )
        .unwrap();
        let e = Element::new("Road", ElementKind::Site(s));
        let id = e.id;
        doc.commit(Transaction::new("r").insert(e)).unwrap();
        // the end dragged 10 m further, as a grip does
        let mut after = doc.model().get(id).unwrap().clone();
        if let ElementKind::Site(s) = &mut after.kind {
            if let crate::site::SiteForm::Area { road: Some(r), .. } = &mut s.form {
                r.axis[1] = DVec2::new(30.0, 0.0);
            }
        }
        let before = doc.model().get(id).unwrap().clone();
        doc.commit(Transaction::new("drag").replace(before, after))
            .unwrap();
        let ElementKind::Site(s) = &doc.model().get(id).unwrap().kind else {
            panic!()
        };
        let crate::site::SiteForm::Area { boundary, .. } = &s.form else {
            panic!()
        };
        let x = boundary.iter().map(|p| p.x).fold(f64::MIN, f64::max);
        assert!((x - 30.0).abs() < 1e-9, "{boundary:?}");
    }

    /// George's road of 2026-12-18 (a corner cut by two bends 18 m apart):
    /// along the x axis to (36, 0), to (50.4, -10.9), down to (50.4, -42).
    fn georges_road() -> Road {
        let mut r = Road::new(
            RoadKind::Road,
            vec![
                DVec2::ZERO,
                DVec2::new(36.0, 0.0),
                DVec2::new(50.4, -10.9),
                DVec2::new(50.4, -42.0),
            ],
        );
        r.radii = vec![0.0, 37.0, 25.0, 0.0];
        r
    }

    #[test]
    fn two_bends_too_close_say_how_much_room_they_need() {
        let r = georges_road();
        let cs = r.curves();
        // both take half of the 18 m between them: neither grows further
        let seg = DVec2::new(36.0, 0.0).distance(DVec2::new(50.4, -10.9));
        for c in &cs {
            let t = c.radius * (c.angle.to_radians() / 2.0).tan();
            assert!((t - seg / 2.0).abs() < 1e-6, "{c:?}");
            let room = c.room.expect("too close");
            assert_eq!((room.a, room.b), (1, 2));
            assert!(room.shared);
            assert!(room.need > seg + 5.0, "{room:?}");
        }
        let ch = checks(&r);
        assert!(ch.iter().any(|c| c.have.contains("as one arc")), "{ch:?}");
    }

    #[test]
    fn a_small_bend_leaves_its_neighbour_the_rest() {
        let mut r = georges_road();
        r.radii = vec![0.0, 37.0, 5.0, 0.0];
        let cs = r.curves();
        let seg = DVec2::new(36.0, 0.0).distance(DVec2::new(50.4, -10.9));
        let t: Vec<f64> = cs
            .iter()
            .map(|c| c.radius * (c.angle.to_radians() / 2.0).tan())
            .collect();
        // the small one as set, the big one more than half the segment
        assert!((cs[1].radius - 5.0).abs() < 1e-6, "{cs:?}");
        assert!(t[0] > seg / 2.0 + 1.0, "{t:?}");
        assert!(t[0] + t[1] <= seg + 1e-6);
    }

    #[test]
    fn two_bends_merged_take_one_arc_as_set() {
        let mut r = georges_road();
        assert!(r.merge_bends(1));
        assert_eq!(r.axis.len(), 3);
        assert!(
            r.axis[1].distance(DVec2::new(50.4, 0.0)) < 1e-6,
            "{:?}",
            r.axis
        );
        assert_eq!(r.radii[1], 37.0);
        let c = r.curves()[0];
        assert!((c.radius - 37.0).abs() < 1e-6, "{c:?}");
        assert!((c.angle - 90.0).abs() < 1e-6);
        assert!(
            checks(&r).iter().all(|c| c.verdict != Verdict::Fails),
            "{:?}",
            checks(&r)
        );
    }

    #[test]
    fn a_footpath_beside_a_road_follows_its_widened_edge() {
        use crate::{Document, Element, ElementKind, Level, Transaction};
        let l = Element::new(
            "L0",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let lid = l.id;
        let mut doc = Document::new();
        doc.commit(Transaction::new("l").insert(l)).unwrap();
        let mut road = georges_road();
        road.merge_bends(1);
        road.radii[1] = 25.0;
        let e = Element::new("Road", ElementKind::Site(super::area(lid, road).unwrap()));
        let id = e.id;
        doc.commit(Transaction::new("r").insert(e)).unwrap();
        // on the right: the inside of the curve, widened
        let f = footpath_beside(doc.model(), id, false, 1.0, 1.5).unwrap();
        let fe = Element::new("Footpath", ElementKind::Site(f));
        let fid = fe.id;
        doc.commit(Transaction::new("f").insert(fe)).unwrap();
        assert_eq!(footpaths_beside(doc.model(), id), [false, true]);
        let host = road_of(doc.model(), id).unwrap().clone();
        let path = road_of(doc.model(), fid).unwrap().clone();
        // its edge on the road's side is the road's right edge 1 m off,
        // all along, the curve's widening included
        let [_, right] = host.edges();
        let line = &path.beside.as_ref().unwrap().line;
        let near = |p: DVec2, poly: &[DVec2]| {
            poly.windows(2)
                .map(|w| {
                    let ab = w[1] - w[0];
                    let t = ((p - w[0]).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
                    p.distance(w[0] + ab * t)
                })
                .fold(f64::MAX, f64::min)
        };
        for p in line {
            let d = near(*p, &right);
            assert!((d - 1.0).abs() < 0.02, "{p:?} {d}");
        }
        // every point of its line is a corner of its area
        assert!(
            path.outline().len() >= 2 * line.len(),
            "{}",
            path.outline().len()
        );
        // the footpath's outer edge (its right) is 1,5 m further
        let [_, outer] = path.edges();
        for p in &outer {
            let d = near(*p, &right);
            assert!((d - 2.5).abs() < 0.05, "{p:?} {d}");
        }
        // the road's bend made larger: the footpath follows
        let mut after = doc.model().get(id).unwrap().clone();
        if let ElementKind::Site(s) = &mut after.kind {
            if let crate::site::SiteForm::Area { road: Some(r), .. } = &mut s.form {
                r.radii[1] = 35.0;
            }
        }
        let before = doc.model().get(id).unwrap().clone();
        doc.commit(Transaction::new("radius").replace(before, after))
            .unwrap();
        let host = road_of(doc.model(), id).unwrap().clone();
        let [_, right] = host.edges();
        let path = road_of(doc.model(), fid).unwrap().clone();
        for p in &path.beside.as_ref().unwrap().line {
            let d = near(*p, &right);
            assert!((d - 1.0).abs() < 0.02, "{p:?} {d}");
        }
        // its start dragged 10 m along: it starts there
        let mut after = doc.model().get(fid).unwrap().clone();
        if let ElementKind::Site(s) = &mut after.kind {
            if let crate::site::SiteForm::Area { road: Some(r), .. } = &mut s.form {
                r.axis[0] += DVec2::new(10.0, 0.3);
            }
        }
        let before = doc.model().get(fid).unwrap().clone();
        doc.commit(Transaction::new("grip").replace(before, after))
            .unwrap();
        let path = road_of(doc.model(), fid).unwrap();
        let b = path.beside.as_ref().unwrap();
        assert!((b.from - 10.0).abs() < 0.05, "{}", b.from);
        assert!(b.to.is_none());
        // a footpath with no green strip needs its safety clearance
        let ch = checks(path);
        assert!(ch
            .iter()
            .any(|c| c.verdict == Verdict::Complies && c.source.contains("8.14.1")));
        let mut narrow = path.clone();
        narrow.beside.as_mut().unwrap().gap = 0.0;
        assert!(checks(&narrow)
            .iter()
            .any(|c| c.verdict == Verdict::Fails && c.source.contains("8.14.2")));
    }

    #[test]
    fn a_road_in_a_built_up_area_wants_footpaths_both_sides() {
        let mut r = georges_road();
        r.place = Some(Place::BuiltUp);
        let ch = side_checks(&r, [false, true]);
        assert!(ch
            .iter()
            .any(|c| c.verdict == Verdict::Fails && c.source.contains("11.2.4")));
        assert!(side_checks(&r, [true, true])
            .iter()
            .all(|c| c.verdict != Verdict::Fails));
        r.place = Some(Place::Private);
        assert!(side_checks(&r, [false, false])
            .iter()
            .all(|c| c.verdict != Verdict::Fails));
        r.kerbs = [Some(0.03), None];
        r.edge = 0.25;
        assert!(side_checks(&r, [false, false])
            .iter()
            .any(|c| c.verdict == Verdict::Fails && c.source.contains("12.3")));
    }

    #[test]
    fn a_narrow_fire_road_fails_82() {
        let mut r = Road::new(RoadKind::Road, vec![DVec2::ZERO, DVec2::new(30.0, 0.0)]);
        r.lane = 2.5;
        r.edge = 0.2;
        let ch = checks(&r);
        assert!(ch
            .iter()
            .any(|c| c.verdict == Verdict::Fails && c.source.contains("§ 82")));
    }
}
