//! Garage doors (George 2026-12-22: "nemame v dverach garazove brany"): a
//! door that is a sectional overhead, a roller, an up-and-over or a
//! side-sliding sectional door in its frame. One description gives its
//! body, its plan, its drawing in the door list and its words.
//!
//! After Lapin BIM's GarageDoors.cs, used under the MIT License: Copyright
//! (c) 2026 Ciuntuc BIM Studio S.R.L. The room a door needs round its
//! opening is indicative, as there; the maker's own is typed over it.

use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};
use std::f64::consts::FRAC_PI_2;

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GarageKind {
    /// Level panels running up and back under the ceiling on two tracks.
    Sectional,
    /// A curtain of slats rolling onto a drum in a box over the head.
    Roller,
    /// One panel tilting up.
    UpAndOver,
    /// Upright panels running round the corner along a side wall, to the
    /// left or right seen from inside.
    SideLeft,
    SideRight,
}

impl GarageKind {
    pub const ALL: [GarageKind; 5] = [
        GarageKind::Sectional,
        GarageKind::Roller,
        GarageKind::UpAndOver,
        GarageKind::SideLeft,
        GarageKind::SideRight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GarageKind::Sectional => "Sectional garage door",
            GarageKind::Roller => "Roller garage door",
            GarageKind::UpAndOver => "Up-and-over garage door",
            GarageKind::SideLeft => "Side-sliding garage door, to the left",
            GarageKind::SideRight => "Side-sliding garage door, to the right",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            GarageKind::Sectional => "sectional",
            GarageKind::Roller => "roller",
            GarageKind::UpAndOver => "up_and_over",
            GarageKind::SideLeft => "side_left",
            GarageKind::SideRight => "side_right",
        }
    }

    pub fn is_side(self) -> bool {
        matches!(self, GarageKind::SideLeft | GarageKind::SideRight)
    }

    /// Made of panels hinged to each other.
    pub fn has_sections(self) -> bool {
        self == GarageKind::Sectional || self.is_side()
    }

    /// IFC4's OperationType, and the words for one of the user's own.
    pub fn ifc_operation(self) -> (&'static str, Option<&'static str>) {
        match self {
            GarageKind::Roller => (".ROLLINGUP.", None),
            GarageKind::Sectional => (".USERDEFINED.", Some("SECTIONAL_OVERHEAD")),
            GarageKind::UpAndOver => (".USERDEFINED.", Some("UP_AND_OVER")),
            GarageKind::SideLeft => (".USERDEFINED.", Some("SECTIONAL_SIDE_LEFT")),
            GarageKind::SideRight => (".USERDEFINED.", Some("SECTIONAL_SIDE_RIGHT")),
        }
    }
}

/// The face of the panels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GarageFinish {
    #[default]
    Ribbed,
    Flat,
    Grooved,
    /// A row of windows in the top panel.
    GlazedTop,
}

impl GarageFinish {
    pub const ALL: [GarageFinish; 4] = [
        GarageFinish::Ribbed,
        GarageFinish::Flat,
        GarageFinish::Grooved,
        GarageFinish::GlazedTop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GarageFinish::Ribbed => "Ribbed panels",
            GarageFinish::Flat => "Flat panels",
            GarageFinish::Grooved => "Grooved panels",
            GarageFinish::GlazedTop => "Windows in the top panel",
        }
    }
}

/// How a sectional door's tracks run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GarageTrack {
    #[default]
    Standard,
    LowHeadroom,
    /// Up over the opening first, then back.
    HighLift,
}

impl GarageTrack {
    pub const ALL: [GarageTrack; 3] = [
        GarageTrack::Standard,
        GarageTrack::LowHeadroom,
        GarageTrack::HighLift,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GarageTrack::Standard => "Standard track",
            GarageTrack::LowHeadroom => "Low-headroom track",
            GarageTrack::HighLift => "High-lift track",
        }
    }
}

/// Where a wicket door stands, seen from inside.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WicketSide {
    #[default]
    Left,
    Centre,
    Right,
}

/// A door for people in a sectional door.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wicket {
    pub width: f64,
    #[serde(default)]
    pub side: WicketSide,
}

/// What makes a door a garage door. Its opening is its nominal size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GarageDoor {
    pub kind: GarageKind,
    #[serde(default)]
    pub finish: GarageFinish,
    /// How many panels; left out, by the door's size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sections: Option<u32>,
    #[serde(default)]
    pub track: GarageTrack,
    /// How far a high-lift track rises over the opening first, metres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lift: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wicket: Option<Wicket>,
    /// The room it needs over the opening, into the garage and beside
    /// the opening, metres; left out, its kind's (indicative).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headroom: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backroom: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sideroom: Option<f64>,
    /// A roller's box outside, not in the garage.
    #[serde(default, skip_serializing_if = "is_false")]
    pub box_outside: bool,
    /// An up-and-over door running back whole on tracks, not a canopy.
    #[serde(default, skip_serializing_if = "is_false")]
    pub retractable: bool,
}

/// The size a new garage door is placed with, a common one: metres.
pub const SIZE: [f64; 2] = [2.5, 2.125];
/// Common sizes, metres (after Lapin BIM's list for Europe).
pub const SIZES: [[f64; 2]; 4] = [[2.375, 2.0], [2.5, 2.125], [3.0, 2.125], [5.0, 2.125]];
/// How far a high-lift track rises when nothing is typed.
pub const LIFT: f64 = 0.6;

const PANEL: f64 = 0.61;
const SIDE_PANEL: f64 = 0.55;
const SLAT: f64 = 0.075;
const SECTION_T: f64 = 0.04;
const ROLLER_T: f64 = 0.012;
const PANEL_T: f64 = 0.03;
const TRACK_W: f64 = 0.035;
const TRACK_H: f64 = 0.05;

/// What a piece of a garage door is made as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Frame,
    Leaf,
    Glass,
    /// Tracks, handles, a roller's bottom rail: bare metal.
    Metal,
}

/// A line of a garage door's plan.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanLine {
    pub points: Vec<DVec2>,
    pub closed: bool,
    /// Over the cut, not cut by it or seen.
    pub over: bool,
}

/// A garage door fitted to an opening: `w` wide, `h` high, its frame `fw`
/// wide and `2·hd` deep. Its own frame of reference: x along the opening, y
/// into the garage from the frame's middle, z up. `left_high`: the left
/// seen from inside is at the greater x.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub g: GarageDoor,
    pub w: f64,
    pub h: f64,
    pub fw: f64,
    pub hd: f64,
    pub left_high: bool,
}

/// A bent track: its flat face, pushed `push` along the face's normal.
#[derive(Clone, Debug, PartialEq)]
pub struct Rail {
    pub face: Vec<DVec3>,
    pub push: DVec3,
}

/// The outline of a strip `half` wide to each side of `line`.
fn ribbon(line: &[DVec2], half: f64) -> Vec<DVec2> {
    let n = line.len();
    let side = |i: usize, s: f64| {
        let a = (line[i] - line[i.saturating_sub(1)]).normalize_or_zero();
        let b = (line[(i + 1).min(n - 1)] - line[i]).normalize_or_zero();
        let m = (a + b).normalize_or_zero();
        // square to the mean of its two stretches, as wide on both
        let wide = m.dot(if i == 0 { b } else { a }).max(0.5);
        line[i] + m.perp() * (s * half / wide)
    };
    let mut out: Vec<DVec2> = (0..n).map(|i| side(i, 1.0)).collect();
    out.extend((0..n).rev().map(|i| side(i, -1.0)));
    out
}

/// Adds a part from its spans along the wall, across it and up.
type Add<'a> = dyn FnMut(Piece, (f64, f64), (f64, f64), (f64, f64)) + 'a;

type Boxes = Vec<(Piece, DVec3, DVec3)>;

fn even(a: f64, b: f64, n: usize) -> Vec<(f64, f64)> {
    let s = (b - a) / n as f64;
    (0..n)
        .map(|i| (a + s * i as f64, a + s * (i + 1) as f64))
        .collect()
}

impl GarageDoor {
    pub fn new(kind: GarageKind) -> GarageDoor {
        GarageDoor {
            kind,
            finish: GarageFinish::Ribbed,
            sections: None,
            track: GarageTrack::Standard,
            lift: None,
            wicket: None,
            headroom: None,
            backroom: None,
            sideroom: None,
            box_outside: false,
            retractable: false,
        }
    }

    /// The room it needs over an opening `h` high.
    pub fn headroom_in(&self, h: f64) -> f64 {
        self.headroom.unwrap_or(match self.kind {
            GarageKind::Sectional => match self.track {
                GarageTrack::Standard => 0.3,
                GarageTrack::LowHeadroom => 0.15,
                GarageTrack::HighLift => self.lift.unwrap_or(LIFT) + 0.3,
            },
            GarageKind::Roller => ((0.3 + 0.06 * h) * 100.0).round() / 100.0,
            GarageKind::UpAndOver if self.retractable => 0.1,
            GarageKind::UpAndOver => 0.05,
            _ => 0.1,
        })
    }

    /// The room it needs into the garage, from the frame's inner face.
    pub fn backroom_in(&self, w: f64, h: f64) -> f64 {
        self.backroom.unwrap_or(match self.kind {
            GarageKind::Sectional if self.track == GarageTrack::HighLift => {
                (h - self.lift.unwrap_or(LIFT)).max(0.5) + 0.5
            }
            GarageKind::Sectional => h + 0.5,
            GarageKind::Roller => self.headroom_in(h),
            GarageKind::UpAndOver if self.retractable => h + 0.2,
            GarageKind::UpAndOver => (h * 2000.0 / 3.0).round() / 1000.0,
            _ => w + self.sideroom_in(),
        })
    }

    /// The room it needs beside the opening.
    pub fn sideroom_in(&self) -> f64 {
        self.sideroom.unwrap_or(match self.kind {
            GarageKind::Sectional => 0.1,
            GarageKind::Roller => 0.08,
            GarageKind::UpAndOver => 0.05,
            _ => 0.3,
        })
    }

    /// How many panels it has in an opening `w` by `h`.
    pub fn sections_in(&self, w: f64, h: f64) -> usize {
        let n = if self.kind.is_side() {
            w / SIDE_PANEL
        } else {
            h / PANEL
        };
        self.sections
            .unwrap_or((n - 1e-9).ceil().max(0.0) as u32)
            .clamp(2, 16) as usize
    }

    /// Its make in the words of the door list.
    pub fn words(&self, w: f64, h: f64, tr: &dyn Fn(&str) -> String) -> String {
        let mut v = vec![tr(self.kind.label())];
        if self.kind.has_sections() {
            v.push(tr("{} panels").replace("{}", &self.sections_in(w, h).to_string()));
        }
        if self.kind != GarageKind::Roller {
            v.push(tr(self.finish.label()).to_lowercase());
        }
        match self.kind {
            GarageKind::Sectional => v.push(tr(self.track.label()).to_lowercase()),
            GarageKind::Roller if self.box_outside => v.push(tr("box outside")),
            GarageKind::Roller => v.push(tr("box inside")),
            GarageKind::UpAndOver if self.retractable => v.push(tr("retractable")),
            GarageKind::UpAndOver => v.push(tr("canopy")),
            _ => {}
        }
        if let Some(d) = self.wicket.filter(|_| self.kind == GarageKind::Sectional) {
            v.push(format!("{} {:.0} mm", tr("wicket door"), d.width * 1000.0));
        }
        v.join(", ")
    }

    /// The room it needs, in the words of the door list.
    pub fn room_words(&self, w: f64, h: f64, tr: &dyn Fn(&str) -> String) -> String {
        let mm = |v: f64| format!("{:.0} mm", v * 1000.0);
        format!(
            "{} {}, {} {}, {} {}",
            tr("room over the opening"),
            mm(self.headroom_in(h)),
            tr("into the garage"),
            mm(self.backroom_in(w, h)),
            tr("beside the opening"),
            mm(self.sideroom_in()),
        )
    }
}

/// A door just made a garage door (or an ordinary one again, when it `was`
/// a garage door) takes the size and the make that go with it.
pub fn settle(o: &mut crate::Opening, was: bool) {
    let now = o.is_garage();
    if now == was {
        return;
    }
    o.division = None;
    if now {
        o.door = None;
        o.threshold = false;
        [o.width, o.height] = SIZE;
    } else {
        let d = crate::joinery::DoorSpec {
            frame: crate::joinery::DoorFrame::Lining,
            leaf: crate::joinery::DoorMaterial::Timber,
            nom_width: 0.8,
            nom_height: 1.97,
            fire: None,
            jamb: None,
            slide: None,
        };
        crate::joinery::apply_door(o, d);
    }
}

impl Fit {
    /// The curtain's or panel's rectangle, x0, x1, z0, z1: lapping the
    /// frame behind it, or within it.
    pub fn curtain(&self) -> [f64; 4] {
        let (a, b, top) = (self.fw, self.w - self.fw, self.h - self.fw);
        let lap = self.fw / 2.0;
        match self.g.kind {
            GarageKind::UpAndOver => [a + 0.005, b - 0.005, 0.01, top - 0.005],
            GarageKind::Roller => [a, b, 0.0, top],
            _ => [a - lap, b + lap, 0.0, top + lap],
        }
    }

    /// Its faces across the wall: the outer one, the one in the garage.
    pub fn plane(&self) -> (f64, f64) {
        match self.g.kind {
            GarageKind::Roller => (-ROLLER_T / 2.0, ROLLER_T / 2.0),
            GarageKind::UpAndOver => (-PANEL_T / 2.0, PANEL_T / 2.0),
            _ => (self.hd, self.hd + SECTION_T),
        }
    }

    fn sections(&self) -> usize {
        self.g.sections_in(self.w, self.h)
    }

    fn wicket(&self) -> Option<[f64; 4]> {
        let d = self
            .g
            .wicket
            .filter(|_| self.g.kind == GarageKind::Sectional)?;
        let [x0, x1, z0, z1] = self.curtain();
        let dw = d.width.min(x1 - x0 - 0.6);
        if dw < 0.4 {
            return None;
        }
        let high = match d.side {
            WicketSide::Centre => None,
            WicketSide::Left => Some(self.left_high),
            WicketSide::Right => Some(!self.left_high),
        };
        let x = match high {
            None => (x0 + x1 - dw) / 2.0,
            Some(true) => x1 - 0.3 - dw,
            Some(false) => x0 + 0.3,
        };
        Some([x, x + dw, z0 + 0.1, (z1 - 0.2).min(z0 + 2.05)])
    }

    /// The windows of a glazed band, none across a wicket door.
    fn windows(&self, [x0, x1, z0, z1]: [f64; 4]) -> Vec<[f64; 4]> {
        let (rail, stile) = (0.08, 0.1);
        let n = (((x1 - x0) / 0.7).round() as usize).max(1);
        let w = (x1 - x0 - (n + 1) as f64 * stile) / n as f64;
        if w < 0.1 || z1 - z0 < 2.0 * rail + 0.1 {
            return vec![];
        }
        (0..n)
            .map(|i| x0 + stile + i as f64 * (w + stile))
            .map(|x| [x, x + w, z0 + rail, z1 - rail])
            .filter(|p| {
                self.wicket()
                    .is_none_or(|d| d[3] < p[2] || p[1] < d[0] || p[0] > d[1])
            })
            .collect()
    }

    /// The panels: each its rectangle, and whether its ribs stand up.
    fn panels(&self) -> Vec<([f64; 4], bool)> {
        let [x0, x1, z0, z1] = self.curtain();
        match self.g.kind {
            GarageKind::Sectional => even(z0, z1, self.sections())
                .into_iter()
                .map(|(a, b)| ([x0, x1, a, b], false))
                .collect(),
            GarageKind::UpAndOver => vec![([x0, x1, z0, z1], true)],
            GarageKind::Roller => vec![],
            _ => even(x0, x1, self.sections())
                .into_iter()
                .map(|(a, b)| ([a, b, z0, z1], false))
                .collect(),
        }
    }

    /// The bands of windows: the top panel, or the top of the panels.
    fn glazed(&self) -> Vec<[f64; 4]> {
        if self.g.finish != GarageFinish::GlazedTop {
            return vec![];
        }
        let ps = self.panels();
        match self.g.kind {
            GarageKind::Sectional => ps.last().map(|p| p.0).into_iter().collect(),
            _ => ps
                .iter()
                .map(|([x0, x1, z0, z1], _)| [*x0, *x1, z1 - ((z1 - z0) / 4.0).min(0.4), *z1])
                .collect(),
        }
    }

    /// The lines on a panel's face: ribs or grooves, as x0, x1, z0, z1.
    fn face_lines(&self, [x0, x1, z0, z1]: [f64; 4], up: bool) -> Vec<[f64; 4]> {
        let (a, b) = if up { (x0, x1) } else { (z0, z1) };
        let n = match self.g.finish {
            GarageFinish::Ribbed if !up && z1 - z0 < 1.0 => 4,
            GarageFinish::Ribbed | GarageFinish::Grooved => {
                (((b - a) / if up { 0.1 } else { 0.125 }).round() as usize).max(2)
            }
            _ => return vec![],
        };
        even(a, b, n)[1..]
            .iter()
            .map(|(v, _)| {
                if up {
                    [*v, *v, z0, z1]
                } else {
                    [x0, x1, *v, *v]
                }
            })
            .collect()
    }

    /// A roller's box across the wall and up: y0, y1, z0, z1.
    pub fn roll_box(&self) -> [f64; 4] {
        let d = self.g.headroom_in(self.h);
        let (a, b) = if self.g.box_outside {
            (0.03 - d, 0.03)
        } else {
            (-0.03, d - 0.03)
        };
        [a, b, self.h, self.h + d]
    }

    /// A sectional door's track: the middle of its level run, its bend.
    fn track(&self) -> (f64, f64) {
        let z = self.h + self.g.headroom_in(self.h) - 0.06;
        let r: f64 = if self.g.track == GarageTrack::LowHeadroom {
            0.1
        } else {
            0.3
        };
        (z, r.min(z - 0.3).max(0.05))
    }

    /// Everything it is built of.
    pub fn boxes(&self) -> Boxes {
        let mut out: Boxes = vec![];
        let mut add = |p: Piece, x: (f64, f64), y: (f64, f64), z: (f64, f64)| {
            let lo = DVec3::new(x.0.min(x.1), y.0.min(y.1), z.0.min(z.1));
            let hi = DVec3::new(x.0.max(x.1), y.0.max(y.1), z.0.max(z.1));
            if (hi - lo).min_element() > 1e-6 {
                out.push((p, lo, hi));
            }
        };
        let (w, h, fw, hd) = (self.w, self.h, self.fw, self.hd);
        add(Piece::Frame, (0.0, fw), (-hd, hd), (0.0, h));
        add(Piece::Frame, (w - fw, w), (-hd, hd), (0.0, h));
        add(Piece::Frame, (fw, w - fw), (-hd, hd), (h - fw, h));
        let [x0, x1, z0, z1] = self.curtain();
        let (yo, yi) = self.plane();
        // a finish stands out only where the frame leaves the face clear
        let (cx0, cx1, cz1) = (x0.max(fw), x1.min(w - fw), z1.min(h - fw));
        let ribbed = self.g.finish == GarageFinish::Ribbed;
        let glazed = self.glazed();
        let joint = 0.002;
        let ps = self.panels();
        for (i, (p, up)) in ps.iter().enumerate() {
            // a thin joint between each two panels
            let mut q = *p;
            let last = i + 1 == ps.len();
            let side = self.g.kind.is_side();
            let (lo, hi) = if side { (0, 1) } else { (2, 3) };
            q[lo] += if i > 0 { joint } else { 0.0 };
            q[hi] -= if last { 0.0 } else { joint };
            let band = glazed
                .iter()
                .find(|b| b[0] < q[1] && b[1] > q[0] && b[2] < q[3] - 1e-6);
            let top = band.map_or(q[3], |b| b[2].max(q[2]));
            // grooves are cut into the face: boards on a thinner panel
            let grooved = self.g.finish == GarageFinish::Grooved;
            let back = if grooved { yo + 0.004 } else { yo };
            add(Piece::Leaf, (q[0], q[1]), (back, yi), (q[2], top));
            if let Some(b) = band {
                let room = [q[0], q[1], top, q[3]];
                let panes = self.windows([room[0], room[1], b[2].max(q[2]), b[3].min(q[3])]);
                if panes.is_empty() {
                    add(Piece::Leaf, (q[0], q[1]), (yo, yi), (top, q[3]));
                } else {
                    let (a, c) = (panes[0][2], panes[0][3]);
                    add(Piece::Leaf, (q[0], q[1]), (yo, yi), (top, a));
                    add(Piece::Leaf, (q[0], q[1]), (yo, yi), (c, q[3]));
                    let mut x = q[0];
                    let ym = (yo + yi) / 2.0;
                    for v in &panes {
                        add(Piece::Leaf, (x, v[0]), (yo, yi), (a, c));
                        add(Piece::Glass, (v[0], v[1]), (ym - 0.01, ym + 0.01), (a, c));
                        x = v[1];
                    }
                    add(Piece::Leaf, (x, q[1]), (yo, yi), (a, c));
                }
            }
            let lines = self.face_lines(*p, *up);
            if ribbed {
                for l in &lines {
                    let (x, z) = if *up {
                        ((l[0] - 0.01, l[0] + 0.01), (z0 + 0.02, cz1 - 0.02))
                    } else {
                        let (a, b) = (q[0].max(cx0) + 0.02, q[1].min(cx1) - 0.02);
                        ((a, b), (l[2] - 0.01, l[2] + 0.01))
                    };
                    if z.1 <= cz1 && x.1 > x.0 {
                        add(Piece::Leaf, x, (yo - 0.005, yo), z);
                    }
                }
            } else if grooved {
                let gap = 0.002;
                let (a, b) = if *up { (q[0], q[1]) } else { (q[2], q[3]) };
                let mut at: Vec<f64> = vec![a];
                at.extend(lines.iter().map(|l| if *up { l[0] } else { l[2] }));
                at.push(b);
                for v in at.windows(2) {
                    let g0 = if v[0] > a { gap } else { 0.0 };
                    let g1 = if v[1] < b { gap } else { 0.0 };
                    let r = (v[0] + g0, v[1] - g1);
                    let (x, z) = if *up {
                        (r, (q[2], q[3]))
                    } else {
                        ((q[0], q[1]), r)
                    };
                    add(Piece::Leaf, x, (yo, back), z);
                }
            }
        }
        let handle = |add: &mut Add, x: f64, z: f64, up: bool, y: (f64, f64)| {
            let (a, b) = if up { (0.015, 0.1) } else { (0.07, 0.015) };
            add(Piece::Metal, (x - a, x + a), y, (z - b, z + b));
        };
        let xm = (x0 + x1) / 2.0;
        let back = hd + self.g.backroom_in(w, h);
        match self.g.kind {
            GarageKind::Sectional => {
                if let Some(d) = self.wicket() {
                    let (t, y) = (0.04, (yo - 0.013, yo));
                    add(Piece::Frame, (d[0], d[0] + t), y, (d[2], d[3]));
                    add(Piece::Frame, (d[1] - t, d[1]), y, (d[2], d[3]));
                    add(Piece::Frame, (d[0] + t, d[1] - t), y, (d[2], d[2] + t));
                    add(Piece::Frame, (d[0] + t, d[1] - t), y, (d[3] - t, d[3]));
                    let x = d[1] - t - 0.07;
                    handle(&mut add, x, d[2] + 0.95, false, (yo - 0.05, yo - 0.03));
                    handle(&mut add, x, d[2] + 0.95, false, (yi + 0.03, yi + 0.05));
                } else {
                    let z = z0 + ((z1 - z0) / self.sections() as f64 / 2.0).min(0.3);
                    handle(&mut add, xm, z, false, (yi, yi + 0.03));
                }
                // the bar between the tracks' ends (`rails` has the tracks)
                let z = self.track().0;
                let end = self.track_end();
                let x = (x0 + TRACK_W, x1 - TRACK_W);
                add(Piece::Metal, x, (end - 0.04, end), (z - 0.02, z + 0.02));
            }
            GarageKind::Roller => {
                add(Piece::Leaf, (x0, x1), (yo, yi), (0.05, z1));
                let mut z = 0.05 + SLAT;
                while z < z1 - 0.01 {
                    add(
                        Piece::Leaf,
                        (x0, x1),
                        (yo - 0.004, yo),
                        (z - 0.006, z + 0.006),
                    );
                    z += SLAT;
                }
                add(Piece::Metal, (x0, x1), (yo - 0.01, yi + 0.01), (0.0, 0.05));
                let b = self.roll_box();
                add(Piece::Frame, (0.0, w), (b[0], b[1]), (b[2], b[3]));
            }
            GarageKind::UpAndOver => {
                let z = z0 + ((z1 - z0) / 2.0).min(1.0);
                handle(&mut add, xm, z, false, (yi, yi + 0.03));
                handle(&mut add, xm, z, false, (yo - 0.03, yo));
                for x in [(x0, x0 + 0.03), (x1 - 0.03, x1)] {
                    if self.g.retractable {
                        let z = h + (self.g.headroom_in(h) - 0.02).max(0.06);
                        add(Piece::Metal, x, (yi, back), (z - TRACK_H, z));
                    } else {
                        // the arms it turns on
                        let z = z0 + (z1 - z0) * 0.55;
                        add(Piece::Metal, x, (yi, yi + 0.35), (z - 0.02, z + 0.02));
                        add(
                            Piece::Metal,
                            x,
                            (yi + 0.02, yi + 0.05),
                            (z0 + 0.1, z - 0.02),
                        );
                    }
                }
            }
            _ => {
                let high = self.runs_high();
                let x = if high { x0 + 0.12 } else { x1 - 0.12 };
                handle(&mut add, x, 1.05, true, (yi, yi + 0.03));
            }
        }
        out
    }

    /// How far into the garage a sectional door's track runs.
    fn track_end(&self) -> f64 {
        let y = self.plane().1 + TRACK_W / 2.0 + 0.005;
        let back = self.hd + self.g.backroom_in(self.w, self.h);
        back.max(y + self.track().1 + 0.05)
    }

    /// The tracks that bend, each in one piece: a sectional door's up beside
    /// the curtain and back under the ceiling, a side-sliding one's across
    /// and round the corner.
    pub fn rails(&self) -> Vec<Rail> {
        let [x0, x1, _, z1] = self.curtain();
        match self.g.kind {
            GarageKind::Sectional => {
                let (z, r) = self.track();
                let y = self.plane().1 + TRACK_W / 2.0 + 0.005;
                let mut line = vec![DVec2::new(y, 0.0)];
                line.extend((0..=8).map(|i| {
                    let a = FRAC_PI_2 * i as f64 / 8.0;
                    DVec2::new(y + r - r * a.cos(), z - r + r * a.sin())
                }));
                line.push(DVec2::new(self.track_end(), z));
                let face = ribbon(&line, TRACK_H / 2.0);
                [x0, x1 - TRACK_W]
                    .into_iter()
                    .map(|x| Rail {
                        face: face.iter().map(|p| DVec3::new(x, p.x, p.y)).collect(),
                        push: DVec3::X * TRACK_W,
                    })
                    .collect()
            }
            GarageKind::SideLeft | GarageKind::SideRight => vec![Rail {
                face: ribbon(&self.side_track(), TRACK_W / 2.0)
                    .iter()
                    .map(|p| p.extend(z1))
                    .collect(),
                push: DVec3::Z * TRACK_H,
            }],
            _ => vec![],
        }
    }

    /// Does a side-sliding door run towards the greater x?
    fn runs_high(&self) -> bool {
        (self.g.kind == GarageKind::SideLeft) == self.left_high
    }

    /// The way a side-sliding door's track runs: across, round the corner
    /// and along the side wall.
    fn side_track(&self) -> Vec<DVec2> {
        let [x0, x1, ..] = self.curtain();
        let y = self.plane().1 + TRACK_W / 2.0 + 0.005;
        let r = self.g.sideroom_in().max(0.05);
        let (from, to, s) = if self.runs_high() {
            (x0, x1, 1.0)
        } else {
            (x1, x0, -1.0)
        };
        let end = (self.hd + self.g.backroom_in(self.w, self.h)).max(y + r + 0.05);
        let mut v = vec![DVec2::new(from, y)];
        v.extend((0..=6).map(|i| {
            let a = FRAC_PI_2 * i as f64 / 6.0;
            DVec2::new(to + s * r * a.sin(), y + r - r * a.cos())
        }));
        v.push(DVec2::new(to + s * r, end));
        v
    }

    /// Its plan: the curtain where it is cut, and what is over the cut: the
    /// tracks, the door as it stands open, a roller's box.
    pub fn plan(&self) -> Vec<PlanLine> {
        let mut out = vec![];
        let rect = |x0: f64, x1: f64, y0: f64, y1: f64, over: bool| PlanLine {
            points: vec![
                DVec2::new(x0, y0),
                DVec2::new(x1, y0),
                DVec2::new(x1, y1),
                DVec2::new(x0, y1),
            ],
            closed: true,
            over,
        };
        let line = |points: Vec<DVec2>, over: bool| PlanLine {
            points,
            closed: false,
            over,
        };
        let [x0, x1, z0, z1] = self.curtain();
        let (yo, yi) = self.plane();
        out.push(rect(x0, x1, yo, yi, false));
        let back = self.hd + self.g.backroom_in(self.w, self.h);
        let tall = z1 - z0;
        match self.g.kind {
            GarageKind::Sectional => {
                let end = self.track_end();
                out.push(rect(x0, x1, yi, end, true));
                // open, it lies as far back as it is high
                let y = yi + tall;
                if y < end - 0.05 {
                    out.push(line(vec![DVec2::new(x0, y), DVec2::new(x1, y)], true));
                }
            }
            GarageKind::Roller => {
                let b = self.roll_box();
                out.push(rect(0.0, self.w, b[0], b[1], true));
            }
            GarageKind::UpAndOver if self.g.retractable => {
                out.push(rect(x0, x1, yi, yi + tall, true));
                if back > yi + tall + 0.05 {
                    for x in [x0, x1] {
                        let from = DVec2::new(x, yi + tall);
                        out.push(line(vec![from, DVec2::new(x, back)], true));
                    }
                }
            }
            // a third of it stays outside
            GarageKind::UpAndOver => out.push(rect(x0, x1, -tall / 3.0, tall * 2.0 / 3.0, true)),
            _ => {
                let t = self.side_track();
                let (a, b) = (t[t.len() - 2], t[t.len() - 1]);
                out.push(line(t.clone(), true));
                // parked along the side wall
                let s = if self.runs_high() { 1.0 } else { -1.0 };
                let end = b.y.min(a.y + x1 - x0);
                let q = [a.x, a.x + s * SECTION_T];
                out.push(rect(q[0].min(q[1]), q[0].max(q[1]), a.y, end, true));
                // the way it runs
                let (xm, l, y) = ((x0 + x1) / 2.0, (x1 - x0) / 4.0, yi + 0.12);
                let tip = DVec2::new(xm + s * l, y);
                out.push(line(vec![DVec2::new(xm - s * l, y), tip], false));
                out.push(line(
                    vec![
                        tip + DVec2::new(-s * 0.08, 0.04),
                        tip,
                        tip + DVec2::new(-s * 0.08, -0.04),
                    ],
                    false,
                ));
            }
        }
        out
    }

    /// Its face as the door list draws it: rectangles and lines, x0, x1, z0,
    /// z1, and whether each is an edge of a part, not a mark on its face.
    pub fn front(&self) -> Vec<([f64; 4], bool)> {
        let [x0, x1, z0, z1] = self.curtain();
        // what the frame leaves in sight
        let (a, b, top) = (
            x0.max(self.fw),
            x1.min(self.w - self.fw),
            z1.min(self.h - self.fw),
        );
        let seen = |q: [f64; 4]| [q[0].max(a), q[1].min(b), q[2], q[3].min(top)];
        let mut out = vec![([0.0, self.w, 0.0, self.h], true), ([a, b, z0, top], true)];
        let glazed = self.glazed();
        for (p, up) in self.panels() {
            out.push((seen(p), true));
            for l in self.face_lines(p, up) {
                out.push((seen(l), false));
            }
        }
        for g in glazed {
            out.extend(self.windows(g).into_iter().map(|w| (seen(w), true)));
        }
        if self.g.kind == GarageKind::Roller {
            let mut z = 0.05 + 2.0 * SLAT;
            while z < top - 0.01 {
                out.push(([a, b, z, z], false));
                z += 2.0 * SLAT;
            }
        }
        out.extend(self.wicket().map(|w| (w, true)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(kind: GarageKind) -> Fit {
        Fit {
            g: GarageDoor::new(kind),
            w: 2.5,
            h: 2.125,
            fw: 0.06,
            hd: 0.05,
            left_high: true,
        }
    }

    #[test]
    fn every_kind_and_finish_fills_its_opening() {
        for kind in GarageKind::ALL {
            for finish in GarageFinish::ALL {
                let mut f = fit(kind);
                f.g.finish = finish;
                let boxes = f.boxes();
                let leaf: f64 = {
                    // the leaf and glass together are as large as the curtain
                    let (yo, yi) = f.plane();
                    let ym = (yo + yi) / 2.0 + 0.001;
                    boxes
                        .iter()
                        .filter(|(p, lo, hi)| {
                            matches!(p, Piece::Leaf | Piece::Glass) && lo.y < ym && hi.y > ym
                        })
                        .map(|(_, lo, hi)| (hi.x - lo.x) * (hi.z - lo.z))
                        .sum()
                };
                let [x0, x1, z0, z1] = f.curtain();
                let whole = (x1 - x0) * (z1 - z0);
                assert!(
                    (leaf / whole - 1.0).abs() < 0.03,
                    "{kind:?} {finish:?}: {leaf} of {whole}"
                );
                let glass = boxes.iter().any(|b| b.0 == Piece::Glass);
                let glazed = finish == GarageFinish::GlazedTop && kind != GarageKind::Roller;
                assert_eq!(glass, glazed, "{kind:?} {finish:?}");
            }
        }
    }

    #[test]
    fn a_sectional_door_runs_back_as_far_as_it_says() {
        let mut f = fit(GarageKind::Sectional);
        assert_eq!(f.g.sections_in(f.w, f.h), 4);
        assert!((f.g.backroom_in(f.w, f.h) - 2.625).abs() < 1e-9);
        let deep = |f: &Fit| f.boxes().iter().map(|b| b.2.y).fold(f64::MIN, f64::max);
        assert!((deep(&f) - 0.05 - 2.625).abs() < 1e-9);
        f.g.backroom = Some(3.0);
        assert!((deep(&f) - 3.05).abs() < 1e-9);
        // the tracks stay under the room it asks for over the opening
        let top = f.boxes().iter().map(|b| b.2.z).fold(f64::MIN, f64::max);
        assert!(top < f.h + f.g.headroom_in(f.h));
    }

    #[test]
    fn left_is_seen_from_inside() {
        let mut f = fit(GarageKind::SideLeft);
        let reach = |f: &Fit| {
            let xs = f.plan().into_iter().flat_map(|l| l.points);
            xs.map(|p| p.x).fold(f64::MIN, f64::max)
        };
        assert!(reach(&f) > f.w + 0.2);
        f.left_high = false;
        assert!(reach(&f) < f.w);
        let mut f = fit(GarageKind::Sectional);
        f.g.wicket = Some(Wicket {
            width: 0.9,
            side: WicketSide::Left,
        });
        assert!(f.wicket().unwrap()[0] > 1.2);
    }

    #[test]
    fn tracks_bend_in_one_piece_and_windows_keep_clear_of_the_wicket() {
        let f = fit(GarageKind::Sectional);
        let rails = f.rails();
        assert_eq!(rails.len(), 2);
        for r in &rails {
            // flat, square to its push, from the floor to under the ceiling
            assert!(r.face.iter().all(|p| (p.x - r.face[0].x).abs() < 1e-9));
            let top = r.face.iter().map(|p| p.z).fold(0.0, f64::max);
            assert!(top > f.h && top < f.h + f.g.headroom_in(f.h));
        }
        assert_eq!(fit(GarageKind::SideLeft).rails().len(), 1);
        assert!(fit(GarageKind::Roller).rails().is_empty());
        let mut f = fit(GarageKind::Sectional);
        f.g.finish = GarageFinish::GlazedTop;
        let panes = |f: &Fit| f.boxes().iter().filter(|b| b.0 == Piece::Glass).count();
        let all = panes(&f);
        f.g.wicket = Some(Wicket {
            width: 0.9,
            side: WicketSide::Left,
        });
        assert!(panes(&f) < all);
    }
}
