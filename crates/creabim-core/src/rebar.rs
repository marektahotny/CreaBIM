//! The reinforcement of a cast element (výstuž prvku): its bar marks
//! (pozície), each a diameter, a shape, a length and a count, as a
//! reinforcement drawing and its schedule (výkaz výstuže) write them.
//!
//! George 2026-12-08 (sample "vystuzeZBprvkov.dxf" + two výkazy): the
//! drawing is made element by element; one numbering of the marks for
//! the whole project; bar lengths in multiples of 50 mm; steel B500B;
//! stirrup hooks by STN EN 1992-1-1 8.5 (Figure 8.5); the mass of a
//! metre the nominal π/4·φ²·7850 kg/m³ (R16 1,578 kg/m).
//!
//! An element with no reinforcement of its own takes the one its check
//! designs (see `creabim_services::rclintel`); one typed by hand is kept
//! on the element ([`crate::members::Beam::rebar`]).

use serde::{Deserialize, Serialize};

/// What a bar mark does in its element, as the drawing names it in
/// brackets after the bar ("DOLNÁ VÝSTUŽ PREKLADU").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Bottom,
    Top,
    Distribution,
    Stirrups,
    Vertical,
    Starters,
    Horizontal,
    /// The L bars at a ring beam's corners and junctions.
    Corner,
}

impl Role {
    pub const ALL: [Role; 8] = [
        Role::Bottom,
        Role::Top,
        Role::Distribution,
        Role::Stirrups,
        Role::Vertical,
        Role::Starters,
        Role::Horizontal,
        Role::Corner,
    ];

    /// The words of the sample drawing, before the element's own word
    /// ("PREKLADU", "VENCA").
    pub fn words(self) -> &'static str {
        match self {
            Role::Bottom => "DOLNÁ VÝSTUŽ",
            Role::Top => "HORNÁ VÝSTUŽ",
            Role::Distribution => "ROZDELOVACIA VÝSTUŽ",
            Role::Stirrups => "STRMENE",
            Role::Vertical => "ZVISLÁ VÝSTUŽ",
            Role::Starters => "ČAKAČKY",
            Role::Horizontal => "VODOROVNÁ VÝSTUŽ",
            Role::Corner => "ROHOVÁ VÝSTUŽ",
        }
    }

    /// Its name in the user interface (English key, translated there).
    pub fn label(self) -> &'static str {
        match self {
            Role::Bottom => "Bottom reinforcement",
            Role::Top => "Top reinforcement",
            Role::Distribution => "Distribution reinforcement",
            Role::Stirrups => "Stirrups",
            Role::Vertical => "Vertical reinforcement",
            Role::Starters => "Starter bars",
            Role::Horizontal => "Horizontal reinforcement",
            Role::Corner => "Corner bars",
        }
    }
}

/// A bar's shape, mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// A straight bar of this length.
    Straight { length: f64 },
    /// A closed stirrup: its outer width and height and the straight
    /// tail of each of its two hooks.
    Stirrup { width: f64, height: f64, hook: f64 },
    /// Bars running on through the element, written in running metres
    /// ("bm"), lapped `lap` mm where one stock bar meets the next.
    Run { metres: f64, lap: f64 },
    /// An L bar: its two legs, outer sizes (a ring beam's corner bar,
    /// lapped with the bars of both arms).
    Angle { a: f64, b: f64 },
    /// A bar along the element, `length` over its bends, both its ends
    /// bent up 90° by `hook` (outer sizes): a lintel's bottom bars that
    /// anchor only with hooks (STN EN 1992-1-1 Figure 8.1 b).
    Hooked { length: f64, hook: f64 },
    /// A bar bent several times in one plane (a stair flight's): its legs
    /// one after another and, between them, how far it turns, degrees,
    /// to the left positive; the legs not used are 0.
    Bent { legs: [f64; 5], turns: [f64; 4] },
}

/// Where a bar lies in the elevation of the element it is drawn in (a
/// stair's): the flight, its start from the flight's first riser, mm
/// (along, up), and which way it sets off, degrees. Bars seen end on
/// (distribution bars) lie one after another from there, at their
/// spacing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarAt {
    pub flight: usize,
    pub at: [f64; 2],
    pub dir: f64,
}

/// Which ends a closer zone is at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneAt {
    #[default]
    Both,
    /// The left end, a column's foot.
    Start,
    /// The right end, a column's top.
    End,
}

impl ZoneAt {
    pub const ALL: [ZoneAt; 3] = [ZoneAt::Both, ZoneAt::Start, ZoneAt::End];

    fn is_both(&self) -> bool {
        *self == ZoneAt::Both
    }

    pub fn label(self) -> &'static str {
        match self {
            ZoneAt::Both => "Both ends",
            ZoneAt::Start => "Start (a column's foot)",
            ZoneAt::End => "End (a column's top)",
        }
    }
}

/// Stirrups closer at the ends (zhustenie strmeňov): from each end
/// inward, `length` mm at `spacing` mm; zones one after another, the
/// rest at the bar's own spacing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub length: f64,
    pub spacing: f64,
    #[serde(default, skip_serializing_if = "ZoneAt::is_both")]
    pub at: ZoneAt,
}

/// One bar mark of an element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    pub role: Role,
    /// Diameter, mm.
    pub phi: f64,
    pub shape: Shape,
    /// How many in the element (for a run: how many run side by side).
    pub count: usize,
    /// Stirrups and the like: their spacing, mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// Stirrups: the closer zones at the ends (the spacing above is the
    /// middle's).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Zone>,
    /// Where it lies, for a stair's bars (else by its role).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<BarAt>,
}

/// An element's reinforcement typed by hand.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reinforcement {
    pub bars: Vec<Bar>,
    /// A ring beam's: the bars of its whole position (V1), not of this one
    /// piece; every piece of the position holds the same ones (see
    /// [`crate::masonry::settle`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
}

/// Steel B500B (George 2026-12-08: the old "10 505 (R)" is not the same
/// steel; SK sellers sell ribbed bars as B500B).
pub const STEEL: &str = "B500B";

/// The bar diameters a mark may take, mm.
pub const DIAMETERS: [f64; 11] = [
    6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 25.0, 32.0,
];

/// Up to the next 50 mm (George 2026-12-08: "áno po 50 mm").
pub fn ceil50(mm: f64) -> f64 {
    (mm / 50.0 - 1e-9).ceil() * 50.0
}

/// Down to 50 mm: a bar that must stay inside the concrete.
pub fn floor50(mm: f64) -> f64 {
    (mm / 50.0 + 1e-9).floor() * 50.0
}

/// The nominal mass of a metre of a bar φ mm: π/4·φ²·7850 kg/m³,
/// rounded to the gram as a schedule writes it (8 → 0,395; 16 → 1,578).
pub fn kg_per_m(phi: f64) -> f64 {
    let m = std::f64::consts::PI / 4.0 * (phi / 1000.0).powi(2) * 7850.0;
    (m * 1000.0).round() / 1000.0
}

/// The straight tail of a stirrup's hook (STN EN 1992-1-1 8.5,
/// Figure 8.5): bent 90° to 150° at least `bend`·φ and `bend_min` mm; a
/// hook of 150° or more `hook`·φ and `hook_min` mm. The stirrups are
/// drawn with 135° hooks, as in the sample, so the bend's larger tail
/// holds (R8: 80 mm).
pub fn stirrup_hook(phi: f64, bend: f64, bend_min: f64) -> f64 {
    (bend * phi).max(bend_min)
}

impl Bar {
    /// What makes two bars the same mark (George's sample: the same
    /// diameter, shape and length share one number, their pieces summed):
    /// "S12/4900", "W8/250x200+80", runs by diameter and lap "R12+580".
    pub fn key(&self) -> String {
        let n = fmt_num;
        match self.shape {
            Shape::Straight { length } => format!("S{}/{}", n(self.phi), n(length)),
            Shape::Stirrup {
                width,
                height,
                hook,
            } => format!("W{}/{}x{}+{}", n(self.phi), n(width), n(height), n(hook)),
            Shape::Run { lap, .. } => format!("R{}+{}", n(self.phi), n(lap)),
            Shape::Angle { a, b } => format!("L{}/{}x{}", n(self.phi), n(a), n(b)),
            Shape::Hooked { length, hook } => {
                format!("U{}/{}+{}", n(self.phi), n(length), n(hook))
            }
            Shape::Bent { legs, turns } => {
                let k = legs.iter().filter(|l| **l > 0.0).count();
                let list = |v: &[f64]| v.iter().map(|x| n(*x)).collect::<Vec<_>>().join(",");
                format!(
                    "B{}/{}@{}",
                    n(self.phi),
                    list(&legs[..k]),
                    list(&turns[..k.saturating_sub(1).min(4)])
                )
            }
        }
    }

    /// The length of one bar, mm (a run's: all its metres).
    pub fn length(&self) -> f64 {
        match self.shape {
            Shape::Straight { length } => length,
            Shape::Stirrup {
                width,
                height,
                hook,
            } => 2.0 * (width + height) + 2.0 * hook,
            Shape::Run { metres, .. } => metres * 1000.0,
            Shape::Angle { a, b } => a + b,
            Shape::Hooked { length, hook } => length + 2.0 * hook,
            Shape::Bent { legs, .. } => legs.iter().sum(),
        }
    }

    /// The bar's line in its element's elevation, mm, as it is placed;
    /// none for bars not placed or seen end on.
    pub fn path(&self) -> Option<Vec<[f64; 2]>> {
        let at = self.at?;
        let (legs, turns): (Vec<f64>, Vec<f64>) = match self.shape {
            Shape::Bent { legs, turns } => (
                legs.iter().copied().filter(|l| *l > 0.0).collect(),
                turns.to_vec(),
            ),
            Shape::Angle { a, b } => (vec![a, b], vec![-90.0]),
            _ => return None,
        };
        Some(walk(at.at, at.dir, &legs, &turns))
    }

    /// Where the bars seen end on lie, mm.
    pub fn dots(&self) -> Vec<[f64; 2]> {
        let (Some(at), Shape::Straight { .. }) = (self.at, self.shape) else {
            return vec![];
        };
        let (s, c) = at.dir.to_radians().sin_cos();
        let step = self.spacing.unwrap_or(0.0);
        (0..self.count)
            .map(|i| {
                let d = i as f64 * step;
                [at.at[0] + c * d, at.at[1] + s * d]
            })
            .collect()
    }

    /// All of this mark in the element, m.
    pub fn metres(&self) -> f64 {
        self.length() / 1000.0 * self.count as f64
    }

    pub fn kg(&self) -> f64 {
        self.metres() * kg_per_m(self.phi)
    }

    /// As the drawing writes it: "ØR12/4900 ks=2", "ØR8/1100 ks=23 á 150
    /// mm", "ØR10 bm=25,00 (STYKOVAŤ S PRESAHOM 600 mm)".
    pub fn text(&self) -> String {
        let phi = format!("ØR{}", fmt_num(self.phi));
        match self.shape {
            Shape::Run { lap, .. } => {
                let mut s = format!("{phi} bm={}", fmt_dec2(self.metres()));
                if lap > 0.0 {
                    s.push_str(&format!(" (STYKOVAŤ S PRESAHOM {} mm)", fmt_num(lap)));
                }
                s
            }
            _ => {
                let mut s = format!("{phi}/{} ks={}", fmt_num(self.length()), self.count);
                if let Some(sp) = self.spacing {
                    // the sample's "á 125, 150, 200 mm"
                    let mut all: Vec<f64> = self.zones.iter().map(|z| z.spacing).collect();
                    all.push(sp);
                    all.sort_by(f64::total_cmp);
                    all.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
                    let t: Vec<String> = all.iter().map(|v| fmt_num(*v)).collect();
                    s.push_str(&format!(" á {} mm", t.join(", ")));
                }
                s
            }
        }
    }
}

/// The points of a line from `at` setting off `dir` degrees, by its
/// legs and the turns between them.
pub fn walk(at: [f64; 2], dir: f64, legs: &[f64], turns: &[f64]) -> Vec<[f64; 2]> {
    let mut out = vec![at];
    let (mut p, mut a) = (at, dir);
    for (i, l) in legs.iter().enumerate() {
        let (s, c) = a.to_radians().sin_cos();
        p = [p[0] + c * l, p[1] + s * l];
        out.push(p);
        a += turns.get(i).copied().unwrap_or(0.0);
    }
    out
}

impl Reinforcement {
    pub fn kg(&self) -> f64 {
        self.bars.iter().map(Bar::kg).sum()
    }
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-6 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}").replace('.', ",")
    }
}

fn fmt_dec2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// What a beam-like element's bars are made from (all mm but the
/// length): its whole length, the cover to its stirrups, the designed
/// bars and stirrups, and how far its top bars run on past each end
/// (into a ring beam it merges with).
#[derive(Clone, Debug)]
pub struct BeamBars {
    pub length_m: f64,
    pub width: f64,
    pub depth: f64,
    pub cover: f64,
    pub bottom: (usize, f64),
    pub top: (usize, f64),
    /// Skin bars on the side faces, both together: count, φ.
    pub sides: (usize, f64),
    /// φ, spacing, legs.
    pub stirrups: (f64, f64, usize),
    pub hook: f64,
    pub top_extend: f64,
    /// The stirrups' closer zones at the ends (the spacing above is the
    /// middle's).
    pub zones: Vec<Zone>,
}

/// The bar marks of a lintel or a beam: bottom and top bars straight
/// along it inside the cover (down to 50 mm, so they stay in the
/// concrete; the top ones up to 50 mm when they run on), closed stirrups
/// round the bars, from the cover at one end to the cover at the other
/// at their spacing.
pub fn beam_bars(b: &BeamBars) -> Vec<Bar> {
    let len = b.length_m * 1000.0;
    let inner = floor50(len - 2.0 * b.cover);
    let mut out = vec![];
    if b.bottom.0 > 0 {
        out.push(Bar {
            role: Role::Bottom,
            phi: b.bottom.1,
            shape: Shape::Straight { length: inner },
            count: b.bottom.0,
            spacing: None,
            zones: vec![],
            at: None,
        });
    }
    if b.top.0 > 0 {
        let length = if b.top_extend > 0.0 {
            ceil50(len - 2.0 * b.cover + 2.0 * b.top_extend)
        } else {
            inner
        };
        out.push(Bar {
            role: Role::Top,
            phi: b.top.1,
            shape: Shape::Straight { length },
            count: b.top.0,
            spacing: None,
            zones: vec![],
            at: None,
        });
    }
    if b.sides.0 > 0 {
        out.push(Bar {
            role: Role::Distribution,
            phi: b.sides.1,
            shape: Shape::Straight { length: inner },
            count: b.sides.0,
            spacing: None,
            zones: vec![],
            at: None,
        });
    }
    let (phi_w, s, legs) = b.stirrups;
    if phi_w > 0.0 && s > 0.0 {
        let places = stirrup_places(len, b.cover, s, &b.zones);
        // outer sizes: the concrete less the cover to the stirrups
        let width = b.width - 2.0 * b.cover;
        let height = b.depth - 2.0 * b.cover;
        let n = places.len();
        // two legs to a stirrup: four legs are the outer one and an inner
        // one a third as wide, the legs evenly across
        let sets = legs.div_ceil(2).max(1);
        for k in 0..sets {
            let w = if k == 0 {
                width
            } else {
                width * (1.0 - 2.0 * k as f64 / (2 * sets - 1) as f64)
            };
            out.push(Bar {
                role: Role::Stirrups,
                phi: phi_w,
                shape: Shape::Stirrup {
                    width: floor_mm(w),
                    height: floor_mm(height),
                    hook: b.hook,
                },
                count: n,
                spacing: Some(s),
                zones: b.zones.clone(),
                at: None,
            });
        }
    }
    // a stirrup's length up to 50 mm too: its legs are its outer sizes
    for bar in &mut out {
        if let Shape::Stirrup {
            width,
            height,
            hook,
        } = bar.shape
        {
            let l = 2.0 * (width + height) + 2.0 * hook;
            let extra = ceil50(l) - l;
            bar.shape = Shape::Stirrup {
                width,
                height,
                hook: hook + extra / 2.0,
            };
        }
    }
    out
}

fn floor_mm(v: f64) -> f64 {
    (v + 1e-9).floor()
}

/// Bars run along a ring beam `length_m` long: `n` side by side, each
/// in stock bars `stock_m` long lapped `lap` mm (the metres include the
/// laps).
pub fn run_bars(role: Role, n: usize, phi: f64, length_m: f64, lap: f64, stock_m: f64) -> Bar {
    let laps = if length_m > stock_m + 1e-9 {
        ((length_m - stock_m) / (stock_m - lap / 1000.0) - 1e-9)
            .ceil()
            .max(1.0) as usize
    } else {
        0
    };
    let metres = length_m + laps as f64 * lap / 1000.0;
    Bar {
        role,
        phi,
        shape: Shape::Run {
            metres: (metres * 100.0).round() / 100.0,
            lap: if laps > 0 { lap } else { 0.0 },
        },
        count: n,
        spacing: None,
        zones: vec![],
        at: None,
    }
}

/// Where the stirrups of an element `len` mm long sit, mm from its left
/// end: the first and the last at the `cover`, each end's `zones` inward
/// at their spacings, the middle at `spacing`. The middle's odd space
/// goes in its middle (at least half a space; else the two middle
/// spaces share it), so every space is at most its zone's spacing.
pub fn stirrup_places(len: f64, cover: f64, spacing: f64, zones: &[Zone]) -> Vec<f64> {
    if spacing <= 0.0 || len <= 2.0 * cover {
        return vec![];
    }
    // one end's stirrups inward, none past `most` from it
    let side = |not: ZoneAt, most: f64| {
        let mut out = vec![cover];
        for z in zones.iter().filter(|z| z.at != not && z.spacing > 0.0) {
            let start = *out.last().unwrap_or(&cover);
            let end = (start + z.length).min(most);
            let mut x = start + z.spacing;
            while x <= end + 1e-6 {
                out.push(x);
                x += z.spacing;
            }
        }
        out
    };
    let right = side(ZoneAt::Start, len / 2.0);
    // a zone at the start alone may run on past the middle
    let most = if zones.iter().any(|z| z.at == ZoneAt::Start) {
        len - right.last().unwrap_or(&cover)
    } else {
        len / 2.0
    };
    let left = side(ZoneAt::End, most);
    let a = *left.last().unwrap_or(&cover);
    let b = len - right.last().unwrap_or(&cover);
    let mut middle = vec![];
    if b - a > 1e-6 {
        let g = b - a;
        let m = (g / spacing + 1e-9).floor() as usize;
        let rem = g - m as f64 * spacing;
        // the spaces from a to b, the odd one in the middle
        let mut spaces: Vec<f64> = vec![spacing; m];
        if rem > 1e-6 {
            if rem >= spacing / 2.0 - 1e-9 || m == 0 {
                spaces.insert(m / 2, rem);
            } else {
                let two = (spacing + rem) / 2.0;
                spaces[m / 2] = two;
                spaces.insert(m / 2, two);
            }
        }
        let mut x = a;
        for sp in &spaces[..spaces.len().saturating_sub(1)] {
            x += sp;
            middle.push(x);
        }
    }
    let mut out = left.clone();
    out.extend(middle);
    if b - a > 1e-6 {
        out.extend(right.iter().rev().map(|x| len - x));
    } else {
        // both sides' zones met in one place
        out.extend(right.iter().rev().skip(1).map(|x| len - x));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stair's bar: up its slope, level, a hook down.
    #[test]
    fn a_bent_bar_runs_leg_after_leg() {
        let (legs, turns) = ([1000.0, 500.0, 100.0, 0.0, 0.0], [-30.0, -90.0, 0.0, 0.0]);
        let s = Shape::Bent { legs, turns };
        let b = Bar {
            role: Role::Bottom,
            phi: 10.0,
            count: 7,
            shape: s,
            spacing: Some(150.0),
            zones: vec![],
            at: None,
        };
        let mut there = b.clone();
        there.at = Some(BarAt {
            flight: 0,
            at: [0.0, 0.0],
            dir: 30.0,
        });
        let p = there.path().unwrap();
        assert_eq!(p.len(), 4);
        assert!((p[1][1] - 500.0).abs() < 1e-6 && (p[2][1] - 500.0).abs() < 1e-6);
        assert!((p[3][1] - 400.0).abs() < 1e-6);
        assert_eq!(b.length(), 1600.0);
        assert_eq!(b.key(), "B10/1000,500,100@-30,-90");
        // one without a place keeps no trace of it in the file
        let j = serde_json::to_string(&b).unwrap();
        assert!(!j.contains("\"at\""));
        assert_eq!(serde_json::from_str::<Bar>(&j).unwrap(), b);
    }

    #[test]
    fn a_zone_at_the_start_alone_may_pass_the_middle() {
        let z = |length, spacing, at| Zone {
            length,
            spacing,
            at,
        };
        let p = stirrup_places(
            3000.0,
            50.0,
            200.0,
            &[
                z(1800.0, 100.0, ZoneAt::Start),
                z(200.0, 100.0, ZoneAt::End),
            ],
        );
        assert_eq!((p[0], *p.last().unwrap()), (50.0, 2950.0));
        assert!(p.windows(2).all(|w| w[1] > w[0] + 1.0));
        let widest = |lo: f64, hi: f64| {
            p.windows(2)
                .filter(|w| w[0] >= lo - 1e-6 && w[1] <= hi + 1e-6)
                .map(|w| w[1] - w[0])
                .fold(0.0, f64::max)
        };
        assert!(widest(50.0, 1850.0) <= 100.0 + 1e-6);
        assert!(widest(2750.0, 2950.0) <= 100.0 + 1e-6);
        assert!(widest(0.0, 3000.0) > 150.0);
    }

    #[test]
    fn masses_are_the_nominal_ones() {
        assert_eq!(kg_per_m(8.0), 0.395);
        assert_eq!(kg_per_m(10.0), 0.617);
        assert_eq!(kg_per_m(12.0), 0.888);
        assert_eq!(kg_per_m(14.0), 1.208);
        // George 2026-12-08: 1,578, not the sample's 1,567
        assert_eq!(kg_per_m(16.0), 1.578);
    }

    #[test]
    fn a_stirrup_is_its_legs_and_two_hooks() {
        // sample P-9: 190/260 with 75/75 hooks = 1050
        let b = Bar {
            role: Role::Stirrups,
            phi: 8.0,
            shape: Shape::Stirrup {
                width: 190.0,
                height: 260.0,
                hook: 75.0,
            },
            count: 23,
            spacing: Some(150.0),
            zones: vec![],
            at: None,
        };
        assert_eq!(b.length(), 1050.0);
        assert_eq!(b.text(), "ØR8/1050 ks=23 á 150 mm");
        // by the norm R8 takes 80 mm tails: 1060, up to 1100
        assert_eq!(stirrup_hook(8.0, 10.0, 70.0), 80.0);
    }

    #[test]
    fn a_lintel_like_the_sample() {
        // P-9: 3,70 m, cover 25: bottom bars 3650 (as in the sample)
        let bars = beam_bars(&BeamBars {
            sides: (0, 0.0),
            length_m: 3.7,
            width: 240.0,
            depth: 310.0,
            cover: 25.0,
            bottom: (4, 16.0),
            top: (2, 12.0),
            stirrups: (8.0, 150.0, 2),
            hook: 80.0,
            top_extend: 0.0,
            zones: vec![],
        });
        assert_eq!(bars[0].length(), 3650.0);
        assert_eq!(bars[0].text(), "ØR16/3650 ks=4");
        assert_eq!(bars[1].length(), 3650.0);
        let st = &bars[2];
        // 190 × 260 outer, 1060 → 1100
        assert_eq!(st.length(), 1100.0);
        // 3650 between the covers: 23 × 150, the odd 200 as two middle
        // spaces of 100, so 26 stirrups, the last at the cover too
        assert_eq!(st.count, 26);
        // every length a multiple of 50 mm
        for b in &bars {
            assert!((b.length() / 50.0).fract().abs() < 1e-9, "{}", b.text());
        }
    }

    #[test]
    fn four_legs_are_two_stirrups() {
        let bars = beam_bars(&BeamBars {
            sides: (0, 0.0),
            length_m: 2.15,
            width: 300.0,
            depth: 250.0,
            cover: 25.0,
            bottom: (3, 8.0),
            top: (2, 8.0),
            stirrups: (6.0, 150.0, 4),
            hook: 70.0,
            top_extend: 0.0,
            zones: vec![],
        });
        let st: Vec<_> = bars.iter().filter(|b| b.role == Role::Stirrups).collect();
        assert_eq!(st.len(), 2);
        assert!(matches!(st[0].shape, Shape::Stirrup { width, .. } if width == 250.0));
        // the inner one a third as wide: legs 0, 83, 166, 250 across
        assert!(matches!(st[1].shape, Shape::Stirrup { width, .. } if width == 83.0));
        assert_eq!(st[0].count, 15);
    }

    #[test]
    fn top_bars_run_on_into_the_ring_beam() {
        let bars = beam_bars(&BeamBars {
            sides: (0, 0.0),
            length_m: 3.7,
            width: 240.0,
            depth: 310.0,
            cover: 25.0,
            bottom: (3, 12.0),
            top: (2, 12.0),
            stirrups: (8.0, 150.0, 2),
            hook: 80.0,
            top_extend: 580.0,
            zones: vec![],
        });
        // 3650 + 2 × 580 = 4810 → 4850
        assert_eq!(bars[1].length(), 4850.0);
    }

    #[test]
    fn stirrups_are_closer_in_the_end_zones() {
        // 2000 long, cover 25: 4 × 125 from each end, the middle á 200
        let z = [Zone {
            length: 500.0,
            spacing: 125.0,
            at: ZoneAt::Both,
        }];
        let p = stirrup_places(2000.0, 25.0, 200.0, &z);
        assert_eq!(p.first(), Some(&25.0));
        assert_eq!(p.last(), Some(&1975.0));
        assert_eq!(&p[..5], &[25.0, 150.0, 275.0, 400.0, 525.0]);
        for w in p.windows(2) {
            let gap = w[1] - w[0];
            let max = if w[0] < 525.0 - 1e-6 || w[1] > 1475.0 + 1e-6 {
                125.0
            } else {
                200.0
            };
            assert!(gap <= max + 1e-6 && gap > 0.0, "{gap} at {}", w[0]);
        }
        // symmetric
        for (a, b) in p.iter().zip(p.iter().rev()) {
            assert!((a + b - 2000.0).abs() < 1e-6);
        }
        let b = Bar {
            role: Role::Stirrups,
            phi: 8.0,
            shape: Shape::Stirrup {
                width: 190.0,
                height: 260.0,
                hook: 75.0,
            },
            count: p.len(),
            spacing: Some(200.0),
            zones: z.to_vec(),
            at: None,
        };
        assert_eq!(b.text(), format!("ØR8/1050 ks={} á 125, 200 mm", p.len()));
    }

    #[test]
    fn an_angle_is_its_two_legs() {
        let b = Bar {
            role: Role::Corner,
            phi: 8.0,
            shape: Shape::Angle { a: 600.0, b: 600.0 },
            count: 4,
            spacing: None,
            zones: vec![],
            at: None,
        };
        assert_eq!(b.length(), 1200.0);
        assert_eq!(b.text(), "ØR8/1200 ks=4");
        assert_eq!(b.key(), "L8/600x600");
    }

    #[test]
    fn runs_count_their_laps() {
        let r = run_bars(Role::Bottom, 2, 10.0, 10.0, 600.0, 12.0);
        assert_eq!(r.metres(), 20.0);
        // 25 m in 12 m bars lapped 0,6 m: 3 bars, 2 laps
        let r = run_bars(Role::Bottom, 2, 10.0, 25.0, 600.0, 12.0);
        assert!((r.metres() - 2.0 * 26.2).abs() < 1e-9);
        assert_eq!(r.text(), "ØR10 bm=52,40 (STYKOVAŤ S PRESAHOM 600 mm)");
    }

    #[test]
    fn a_hand_typed_reinforcement_survives_saving() {
        let r = Reinforcement {
            bars: vec![Bar {
                role: Role::Top,
                phi: 12.0,
                shape: Shape::Straight { length: 4900.0 },
                count: 2,
                spacing: None,
                zones: vec![],
                at: None,
            }],
            whole: false,
        };
        let s = serde_json::to_string(&r).unwrap();
        let back: Reinforcement = serde_json::from_str(&s).unwrap();
        assert_eq!(back, r);
    }

    #[test]
    fn the_same_diameter_shape_and_length_is_one_key() {
        let b = |role, length| Bar {
            role,
            phi: 12.0,
            shape: Shape::Straight { length },
            count: 2,
            spacing: None,
            zones: vec![],
            at: None,
        };
        assert_eq!(
            b(Role::Top, 4900.0).key(),
            b(Role::Distribution, 4900.0).key()
        );
        assert_ne!(b(Role::Top, 4900.0).key(), b(Role::Top, 4850.0).key());
        let w = Bar {
            role: Role::Stirrups,
            phi: 8.0,
            shape: Shape::Stirrup {
                width: 190.0,
                height: 260.0,
                hook: 80.0,
            },
            count: 23,
            spacing: Some(150.0),
            zones: vec![],
            at: None,
        };
        assert_eq!(w.key(), "W8/190x260+80");
    }
}
