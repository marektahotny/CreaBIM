//! Sliding doors (posuvné dvere, George 2026-12-29): a leaf sliding on
//! rails along the wall's face, or into a pocket (stavebné puzdro) built
//! into a masonry or a drywall partition.
//!
//! A sliding door is a door as joinery ([`crate::joinery::DoorSpec`]) with
//! [`DoorSpec::slide`](crate::joinery::DoorSpec::slide) set. Its nominal
//! size is its clear passage (800 × 1970), the opening in the finished wall
//! follows from it, and for a pocket so do the case beside it and the rough
//! opening to be left for the whole of it in the wall.
//!
//! The pocket's sizes are those of the maker's tables for single and double
//! doors (JAP, Katalog stavebních pouzder, NORMA STANDARD and KOMFORT, read
//! 2026-12-29). For a clear passage D × J, mm:
//!
//! | | single | double |
//! |---|---|---|
//! | passage in the case B | D + 60 | D + 60 |
//! | leaf | (D + 50) × (J + 15) | 2 × ((D − 50) / 2 + 50) × (J + 15) |
//! | sheet pocket A | leaf + 15 | leaf + 15, on both sides |
//! | case E × H | (2 D + 145) × (J + 90) | (B + 2 A) × (J + 90) |
//! | rough opening, drywall | E × H | E × H |
//! | rough opening, masonry | (E + 40) × (H + 20) | (E + 40) × (H + 20) |
//!
//! and the case is 100 mm deep (87 inside) in a finished partition of 125
//! mm, 75 (62 inside) in one of 100 mm. No maker is named in any output.

use crate::{Model, Opening, OpeningKind, Wall};
use serde::{Deserialize, Serialize};

/// How a sliding door slides.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideKind {
    /// On rails along the wall's face.
    OnWall,
    /// Into a pocket in the wall.
    #[default]
    Pocket,
}

impl SlideKind {
    pub const ALL: [SlideKind; 2] = [SlideKind::OnWall, SlideKind::Pocket];

    pub fn label(self) -> &'static str {
        match self {
            SlideKind::OnWall => "Sliding along the wall",
            SlideKind::Pocket => "Sliding into a pocket",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            SlideKind::OnWall => "wall",
            SlideKind::Pocket => "pocket",
        }
    }

    pub fn of_code(s: &str) -> Option<SlideKind> {
        SlideKind::ALL.into_iter().find(|k| k.code() == s)
    }
}

/// The partition a pocket is made for: they are different products, with
/// different rough openings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PocketWall {
    #[default]
    Masonry,
    Drywall,
}

impl PocketWall {
    pub const ALL: [PocketWall; 2] = [PocketWall::Masonry, PocketWall::Drywall];

    pub fn label(self) -> &'static str {
        match self {
            PocketWall::Masonry => "Pocket for masonry",
            PocketWall::Drywall => "Pocket for drywall",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            PocketWall::Masonry => "masonry",
            PocketWall::Drywall => "drywall",
        }
    }

    pub fn of_code(s: &str) -> Option<PocketWall> {
        PocketWall::ALL.into_iter().find(|k| k.code() == s)
    }
}

/// The two depths a pocket's case is made in and the finished partition
/// each is for, m.
pub const CASES: [(f64, f64); 2] = [(0.1, 0.125), (0.075, 0.1)];
/// How much wider and higher than the clear passage a pocket's leaf is, m.
pub const LEAF_OVER: (f64, f64) = (0.05, 0.015);
/// What the case leaves of the passage for the lining, both jambs, m.
const LINING: f64 = 0.06;
/// The head of the lining, as deep as its jambs, m.
const HEAD: f64 = 0.03;
/// The sheet pocket over its leaf, m.
const POCKET_OVER: f64 = 0.015;
/// The case over the clear passage's height (the rail), m.
const CASE_HEAD: f64 = 0.09;
/// The post at the closing side of a single door's case, m.
const POST: f64 = 0.02;
/// The rough opening in masonry over the case, across both sides and up, m.
const MASONRY_ROOM: (f64, f64) = (0.04, 0.02);
/// The clear passages the cases are made in, single and double leaf, m.
pub const PASSAGES: [(f64, f64); 2] = [(0.6, 1.2), (1.25, 2.45)];
/// The clear heights they are made in, m: the lowest and the highest.
pub const HEIGHTS: (f64, f64) = (1.97, 2.7);

/// The rail's cover on the wall over a leaf sliding along it: twice the
/// door's nominal width and 170 mm long, standing 85 mm off the wall, the
/// leaf within 80 mm (SEPOS, "Posuvné dvere na stenu", read 2026-12-29).
pub const RAIL_OVER: f64 = 0.17;
pub const RAIL_DEPTH: f64 = 0.085;

/// What makes a door a sliding one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SlidingDoor {
    pub kind: SlideKind,
    /// Two leaves parting from the middle instead of one.
    pub double: bool,
    /// What a pocket is built into.
    pub wall: PocketWall,
    /// The depth of a pocket's case across the wall, m.
    pub case: f64,
    /// How far a pocket stands off the wall's middle, m, towards its left.
    pub shift: f64,
    /// How much wider than the clear passage a leaf on the wall is, m.
    pub lap: f64,
}

impl Default for SlidingDoor {
    fn default() -> Self {
        SlidingDoor {
            kind: SlideKind::Pocket,
            double: false,
            wall: PocketWall::Masonry,
            case: CASES[0].0,
            shift: 0.0,
            lap: LEAF_OVER.0,
        }
    }
}

/// A box of a wall that a pocket takes out of it: along the wall, up it
/// from its base and across it (its left positive), from and to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Void {
    pub u: (f64, f64),
    pub v: (f64, f64),
    pub s: (f64, f64),
}

impl Void {
    pub fn volume(&self) -> f64 {
        (self.u.1 - self.u.0) * (self.v.1 - self.v.0) * (self.s.1 - self.s.0)
    }
}

impl SlidingDoor {
    /// A sliding door `kind` as `wall` takes it: a pocket for what the
    /// wall is made of, its case as deep as the wall has room for.
    pub fn fitting(kind: SlideKind, model: &Model, wall: crate::ElementId) -> SlidingDoor {
        let mut d = SlidingDoor {
            kind,
            ..SlidingDoor::default()
        };
        let Some(e) = model.get(wall) else { return d };
        let crate::ElementKind::Wall(w) = &e.kind else {
            return d;
        };
        if is_drywall(model, e) {
            d.wall = PocketWall::Drywall;
        }
        if w.thickness < CASES[0].1 - 1e-6 {
            d.case = CASES[1].0;
        }
        d
    }

    /// The width of one leaf and its height for a clear passage `w` × `h`.
    pub fn leaf(&self, w: f64, h: f64) -> (f64, f64) {
        let over = match self.kind {
            SlideKind::Pocket => LEAF_OVER.0,
            SlideKind::OnWall => self.lap,
        };
        let one = if !self.double {
            w + over
        } else if self.kind == SlideKind::Pocket {
            (w - 0.05) / 2.0 + over
        } else {
            (w + over) / 2.0
        };
        (one, h + LEAF_OVER.1)
    }

    /// The opening in the finished wall a pocket's lining fills.
    pub fn opening(&self, w: f64, h: f64) -> (f64, f64) {
        (w + LINING, h + HEAD)
    }

    /// The whole case, wide and high.
    pub fn case_size(&self, w: f64, h: f64) -> (f64, f64) {
        let a = self.pocket(w, h);
        let wide = if self.double { 2.0 * a } else { a + POST };
        (w + LINING + wide, h + CASE_HEAD)
    }

    /// How far the sheet pocket runs into the wall from the opening.
    pub fn pocket(&self, w: f64, h: f64) -> f64 {
        self.leaf(w, h).0 + POCKET_OVER
    }

    /// The rough opening to be left in the wall for the case.
    pub fn rough(&self, w: f64, h: f64) -> (f64, f64) {
        let (e, ch) = self.case_size(w, h);
        match self.wall {
            PocketWall::Masonry => (e + MASONRY_ROOM.0, ch + MASONRY_ROOM.1),
            PocketWall::Drywall => (e, ch),
        }
    }

    /// The room inside the pocket across the wall: the case less its
    /// sheets and battens.
    pub fn inside(&self) -> f64 {
        (self.case - 0.013).max(0.02)
    }

    /// The finished partition the case is made for, at the least.
    pub fn least_wall(&self) -> f64 {
        self.case + 0.025
    }
}

/// Is `e` a wall of plasterboard on studs: a maker's drywall system, or
/// layers of plasterboard with no masonry or concrete between?
fn is_drywall(model: &Model, e: &crate::Element) -> bool {
    let Some((_, a)) = crate::assembly::assembly_of(model, e) else {
        return false;
    };
    if a.drywall.is_some() {
        return true;
    }
    a.layers.iter().any(|l| {
        l.material.and_then(|m| model.get(m)).is_some_and(|m| {
            let n = m.name.to_lowercase();
            [
                "sadrokart",
                "sádrokart",
                "plasterboard",
                "gypsum board",
                "drywall",
            ]
            .iter()
            .any(|w| n.contains(w))
        })
    })
}

impl Opening {
    /// Its sliding, if it is a door that slides.
    pub fn sliding(&self) -> Option<&SlidingDoor> {
        if self.kind != OpeningKind::Door || self.garage.is_some() {
            return None;
        }
        self.door.as_ref()?.slide.as_ref()
    }

    /// Its clear passage and its sliding, for a door into a pocket.
    fn pocketed(&self) -> Option<(f64, f64, &SlidingDoor)> {
        let s = self.sliding().filter(|s| s.kind == SlideKind::Pocket)?;
        let d = self.door.as_ref()?;
        Some((d.nom_width, d.nom_height, s))
    }

    /// How far its pocket runs into the wall before its start and past its
    /// end, along the wall; nothing for any other opening.
    pub fn pocket_reach(&self) -> (f64, f64) {
        let Some((w, h, s)) = self.pocketed() else {
            return (0.0, 0.0);
        };
        let a = s.pocket(w, h);
        match (s.double, self.flip_hand) {
            (true, _) => (a, a),
            // it slides towards the jamb it would hang on
            (false, false) => (a, 0.0),
            (false, true) => (0.0, a),
        }
    }

    /// Where its pocket's case stands across `wall`, kept inside it with a
    /// skin on both faces.
    pub fn pocket_span(&self, wall: &Wall) -> Option<(f64, f64)> {
        let (.., s) = self.pocketed()?;
        let t = wall.thickness / 2.0 - 0.005;
        let half = (s.case / 2.0).min(t.max(0.001));
        let c = s.shift.clamp(half - t.max(half), t.max(half) - half);
        Some((c - half, c + half))
    }

    /// What its pocket takes out of `wall` beside the opening itself: the
    /// sheet pockets and the rail over the passage.
    pub fn pocket_voids(&self, wall: &Wall) -> Vec<Void> {
        let (Some((_, h, _)), Some(s)) = (self.pocketed(), self.pocket_span(wall)) else {
            return vec![];
        };
        let (l, r) = self.pocket_reach();
        let (u0, u1) = (self.offset, self.offset + self.width);
        let top = self.sill + h + CASE_HEAD;
        let mut out = vec![];
        for u in [(u0 - l, u0), (u1, u1 + r)] {
            if u.1 - u.0 > 1e-6 {
                out.push(Void {
                    u,
                    v: (self.sill, top),
                    s,
                });
            }
        }
        out.push(Void {
            u: (u0, u1),
            v: (self.sill + self.height, top),
            s,
        });
        // kept to the wall
        out.retain_mut(|x| {
            x.u = (x.u.0.max(0.0), x.u.1.min(wall.length()));
            x.v = (x.v.0.max(0.0), x.v.1.min(wall.height));
            x.u.1 - x.u.0 > 1e-6 && x.v.1 - x.v.0 > 1e-6
        });
        out
    }

    /// The opening the wall's structure has to leave for it: the whole
    /// rough opening of a pocket, so a lintel spans its case too; itself
    /// for any other.
    pub fn structural(&self) -> Opening {
        let mut o = self.clone();
        let Some((w, h, s)) = self.pocketed() else {
            return o;
        };
        let (rw, rh) = s.rough(w, h);
        let (l, r) = self.pocket_reach();
        // the case with its closing post, in the middle of its rough opening
        let post = if s.double { 0.0 } else { POST };
        let (from, to) = if self.flip_hand && !s.double {
            (-post, self.width + r)
        } else {
            (-l, self.width + if s.double { r } else { post })
        };
        o.offset = self.offset + (from + to) / 2.0 - rw / 2.0;
        o.width = rw;
        o.height = rh;
        o.flip_hand = false;
        if let Some(d) = &mut o.door {
            d.slide = None;
        }
        o
    }
}

/// Keep a sliding door's nominal size with its opening after the opening
/// itself was drawn wider or higher.
pub fn settle(o: &mut Opening) {
    if o.sliding().is_none() {
        return;
    }
    let (w, h) = (o.width, o.height);
    let Some(d) = &mut o.door else { return };
    let (ow, oh) = d.opening();
    d.nom_width = ((d.nom_width + w - ow).max(0.3) * 1000.0).round() / 1000.0;
    d.nom_height = ((d.nom_height + h - oh).max(1.0) * 1000.0).round() / 1000.0;
}

/// What keeps a pocket from being built where door `o` has it, each in
/// words to be translated, with what goes in for `{}`.
pub fn issues(model: &Model, o: &Opening) -> Vec<(&'static str, String)> {
    let mut out = vec![];
    let Some((w, h, s)) = o.pocketed() else {
        return out;
    };
    let Some(crate::ElementKind::Wall(wall)) = model.get(o.host).map(|e| &e.kind) else {
        return out;
    };
    let mm = |v: f64| format!("{:.0}", v * 1000.0);
    if wall.is_arc() {
        out.push(("A pocket needs a straight wall.", String::new()));
    }
    if wall.thickness < s.least_wall() - 1e-6 {
        out.push((
            "The wall is too thin for this pocket: finished it must be at least {} mm.",
            mm(s.least_wall()),
        ));
    }
    let r = o.structural();
    let (lo, hi) = crate::walls::clear_span(model, o.host);
    if r.offset < lo - 1e-6 || r.offset + r.width > hi + 1e-6 {
        out.push((
            "The pocket does not fit into the wall: its rough opening is {} mm wide.",
            mm(r.width),
        ));
    }
    // two openings whose rough openings meet
    let hit = model.dependents(o.host).into_iter().any(|x| {
        matches!(model.get(x).map(|e| &e.kind), Some(crate::ElementKind::Opening(p)) if p != o && {
            let p = p.structural();
            p.offset < r.offset + r.width - 1e-6
                && p.offset + p.width > r.offset + 1e-6
                && p.sill < r.sill + r.height - 1e-6
                && p.sill + p.height > r.sill + 1e-6
        })
    });
    if hit {
        out.push((
            "The pocket runs into another opening in the wall.",
            String::new(),
        ));
    }
    let (a, b) = PASSAGES[usize::from(s.double)];
    if w < a - 1e-6 || w > b + 1e-6 {
        out.push((
            "Pockets are made for clear passages {} mm wide.",
            format!("{}–{}", mm(a), mm(b)),
        ));
    }
    if h < HEIGHTS.0 - 1e-6 || h > HEIGHTS.1 + 1e-6 {
        out.push((
            "Pockets are made for clear passages {} mm high.",
            format!("{}–{}", mm(HEIGHTS.0), mm(HEIGHTS.1)),
        ));
    }
    out
}

/// A pocket as the take-off lists it: what it is built into, its clear
/// passage, its case's depth and the finished wall it is for.
pub fn pocket_label(o: &Opening) -> Option<String> {
    let (w, h, s) = o.pocketed()?;
    let mm = |v: f64| format!("{:.0}", v * 1000.0);
    Some(format!(
        "{}, {} {} × {} mm, {} {} mm",
        crate::words::tr(match (s.wall, s.double) {
            (PocketWall::Masonry, false) => "Sliding door pocket for masonry, single leaf",
            (PocketWall::Masonry, true) => "Sliding door pocket for masonry, double leaf",
            (PocketWall::Drywall, false) => "Sliding door pocket for drywall, single leaf",
            (PocketWall::Drywall, true) => "Sliding door pocket for drywall, double leaf",
        }),
        crate::words::tr("clear passage"),
        mm(w),
        mm(h),
        crate::words::tr("case depth"),
        mm(s.case),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: (f64, f64), b: (f64, f64)) {
        assert!(
            (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
            "{a:?} {b:?}"
        );
    }

    /// The maker's tables, single and double leaf, row by row.
    #[test]
    fn a_pocket_has_the_sizes_of_the_makers_tables() {
        let one = SlidingDoor::default();
        let dry = SlidingDoor {
            wall: PocketWall::Drywall,
            ..one
        };
        for (d, e, a, b, c) in [
            (0.6, 1.345, 0.665, 0.66, 0.65),
            (0.8, 1.745, 0.865, 0.86, 0.85),
            (1.2, 2.545, 1.265, 1.26, 1.25),
        ] {
            near(one.case_size(d, 1.97), (e, 2.06));
            near(one.rough(d, 1.97), (e + 0.04, 2.08));
            near(dry.rough(d, 1.97), (e, 2.06));
            near(one.leaf(d, 1.97), (c, 1.985));
            near((one.pocket(d, 1.97), one.opening(d, 1.97).0), (a, b));
        }
        near(one.rough(0.8, 2.1), (1.785, 2.21));
        let two = SlidingDoor {
            double: true,
            ..one
        };
        for (d, e, a, c) in [(1.25, 2.64, 0.665, 0.65), (2.45, 5.04, 1.265, 1.25)] {
            near(two.case_size(d, 1.97), (e, 2.06));
            near(two.rough(d, 1.97), (e + 0.04, 2.08));
            near((two.pocket(d, 1.97), two.leaf(d, 1.97).0), (a, c));
        }
    }
}
