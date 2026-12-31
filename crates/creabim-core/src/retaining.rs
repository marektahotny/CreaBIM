//! Retaining walls (George 2026-12-22: "oporné steny ... aj so základom,
//! ktorý je vždy v tvare L a môže meniť rozmery"): a stem along a path of
//! straight and curved pieces, on a footing that runs back under the high
//! ground, so that the section is an L; a toe in front of the stem makes it
//! an inverted T. Faces upright or battered, a key under the footing. It
//! stands at the heights typed, or takes them from the terrain, stepping at
//! its corners.
//!
//! After Lapin BIM's RetainingWalls.cs and BatteredWalls.cs, used under the
//! MIT License: Copyright (c) 2026 Ciuntuc BIM Studio S.R.L. The sizes a new
//! one starts with are Lapin's; nothing here is a check of its stability.

use crate::drawpath::DrawnPath;
use crate::members::{Grip, GripMove};
use crate::{ElementId, Model};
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

/// How far beside the stem the terrain is read.
const PROBE: f64 = 0.5;
/// The least height the stem keeps over its footing.
const LEAST: f64 = 0.05;
/// How far a corner's mitre may run out, in footing widths.
const MITRE: f64 = 4.0;

/// A retaining wall (oporná stena).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RetainingWall {
    pub level: ElementId,
    /// The middle of its crown.
    pub points: Vec<DVec2>,
    /// How each piece bends, as [`DrawnPath::bulges`]; empty: all straight.
    #[serde(default, skip_serializing_if = "straight")]
    pub bulges: Vec<f64>,
    /// The last point joins the first.
    #[serde(default, skip_serializing_if = "off")]
    pub closed: bool,
    /// The high ground is to the left of the path; else to its right.
    #[serde(default, skip_serializing_if = "off")]
    pub high_left: bool,
    /// The low ground in front of it, above its level. Not used while it
    /// follows the terrain, except where there is none.
    #[serde(default, skip_serializing_if = "zero")]
    pub base_offset: f64,
    /// The crown above the low ground.
    pub height: f64,
    /// The same at the path's end, for a sloping crown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_end: Option<f64>,
    /// Its heights come from the terrain, each piece level: the crown this
    /// far above the high ground, the footing under the low one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub above: Option<f64>,
    /// The stem's thickness at its crown.
    pub thickness: f64,
    /// How steep the faces are, n:1 (10 leans 1 m in 10 m); 0 is upright.
    #[serde(default, skip_serializing_if = "zero")]
    pub front_batter: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub back_batter: f64,
    /// The footing's top under the low ground.
    pub embed: f64,
    /// The footing in front of the stem; 0 for an L.
    #[serde(default, skip_serializing_if = "zero")]
    pub toe: f64,
    /// The footing behind the stem, under the high ground.
    pub heel: f64,
    /// The footing's thickness.
    pub footing: f64,
    /// A key under the footing: its width and depth, both 0 for none.
    #[serde(default, skip_serializing_if = "zero")]
    pub key_width: f64,
    #[serde(default, skip_serializing_if = "zero")]
    pub key_depth: f64,
    /// From the footing's front edge to the key; none: in its middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<ElementId>,
}

/// The wall across one place of its path. Offsets run from the path
/// towards the high ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    /// On the path.
    pub at: DVec2,
    /// Per metre of offset: square to the path, along a corner's mitre.
    pub way: DVec2,
    /// The low ground there.
    pub ground: f64,
    pub crown: f64,
    /// The footing's top and underside.
    pub footing: f64,
    pub bottom: f64,
    /// How high the stem is where it is highest at this level: its foot
    /// there sets the footing's edges, which run straight on under a
    /// sloping crown.
    pub deep: f64,
}

impl Station {
    pub fn point(&self, w: f64) -> DVec2 {
        self.at + self.way * w
    }

    fn levels(&self) -> [f64; 3] {
        [self.crown, self.footing, self.bottom]
    }
}

/// How high one piece stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leg {
    ground: f64,
    /// The crown at its start and end.
    crown: [f64; 2],
    footing: f64,
    deep: f64,
    /// It lies on no terrain though it should follow it.
    adrift: bool,
    /// The terrain is, on the whole, lower behind it than in front.
    wrong_side: bool,
}

/// What a grip of one sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetainingGrip {
    Point(usize),
    /// A piece's middle: it bends the piece.
    Middle(usize),
    Crown,
    CrownEnd,
    Toe,
    Heel,
    Underside,
}

/// What it comes to in the take-off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RetainingQuantities {
    /// Along the path.
    pub length: f64,
    /// The stem's front face from the footing to the crown.
    pub face: f64,
    /// Of concrete, the footing and the key with it.
    pub volume: f64,
}

impl RetainingWall {
    pub fn new(level: ElementId, path: DrawnPath) -> Self {
        RetainingWall {
            level,
            bulges: if straight(&path.bulges) {
                vec![]
            } else {
                path.bulges
            },
            points: path.points,
            closed: path.closed,
            high_left: true,
            base_offset: 0.0,
            height: 1.0,
            height_end: None,
            above: None,
            thickness: 0.3,
            front_batter: 0.0,
            back_batter: 0.0,
            embed: 0.3,
            toe: 0.0,
            heel: 0.5,
            footing: 0.3,
            key_width: 0.0,
            key_depth: 0.0,
            key_at: None,
            material: None,
        }
    }

    pub fn path(&self) -> DrawnPath {
        DrawnPath {
            points: self.points.clone(),
            bulges: self.bulges.clone(),
            closed: self.closed,
        }
    }

    pub fn has_key(&self) -> bool {
        self.key_width > 0.0 && self.key_depth > 0.0
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.points.len() < if self.closed { 3 } else { 2 }
            && !(self.closed && self.points.len() == 2 && !straight(&self.bulges))
        {
            return Err("a retaining wall's path needs two points".into());
        }
        if self.points.iter().any(|p| !p.is_finite()) || self.bulges.iter().any(|k| !k.is_finite())
        {
            return Err("a retaining wall's points must be finite".into());
        }
        if self
            .path()
            .pieces()
            .iter()
            .any(|(a, b, _)| a.distance(*b) < 0.01)
        {
            return Err("two points of a retaining wall are in one place".into());
        }
        for (v, what) in [
            (self.thickness, "thickness"),
            (self.height, "height"),
            (self.height_end.unwrap_or(1.0), "height at its end"),
            (self.footing, "footing thickness"),
        ] {
            if !(v.is_finite() && v >= 0.05) {
                return Err(format!("a retaining wall's {what} must be 5 cm or more"));
            }
        }
        for v in [
            self.front_batter,
            self.back_batter,
            self.embed,
            self.toe,
            self.heel,
            self.key_width,
            self.key_depth,
            self.key_at.unwrap_or(0.0),
        ] {
            if !(v.is_finite() && v >= 0.0) {
                return Err("a retaining wall's sizes cannot be negative".into());
            }
        }
        if !self.base_offset.is_finite() || !self.above.unwrap_or(0.0).is_finite() {
            return Err("a retaining wall's heights must be finite".into());
        }
        Ok(())
    }

    /// The stem's two faces `h` under the crown, as offsets.
    pub fn faces(&self, h: f64) -> (f64, f64) {
        let run = |n: f64| if n > 0.0 { h / n.max(0.2) } else { 0.0 };
        let t = self.thickness / 2.0;
        (-t - run(self.front_batter), t + run(self.back_batter))
    }

    /// The footing's two edges at a station, as offsets.
    pub fn edges(&self, s: &Station) -> (f64, f64) {
        let (f, b) = self.faces(s.deep);
        (f - self.toe, b + self.heel)
    }

    /// The footing's width at the path's start.
    pub fn footing_width(&self, model: &Model) -> f64 {
        self.runs(model)
            .first()
            .and_then(|r| r.first())
            .map_or(0.0, |s| {
                let (a, b) = self.edges(s);
                b - a
            })
    }

    /// Its section at a station, anticlockwise: (offset, height). Always as
    /// many points, some of them in one place.
    pub fn section(&self, s: &Station) -> Vec<DVec2> {
        let (fa, fb) = self.edges(s);
        let (wf, wb) = self.faces(s.crown - s.footing);
        let t = self.thickness / 2.0;
        let p = DVec2::new;
        let mut out = vec![p(fa, s.bottom)];
        if self.has_key() {
            let w = self.key_width.min(fb - fa);
            let a = fa + self.key_at.unwrap_or((fb - fa - w) / 2.0).min(fb - fa - w);
            let z = s.bottom - self.key_depth;
            out.extend([p(a, s.bottom), p(a, z), p(a + w, z), p(a + w, s.bottom)]);
        }
        out.extend([
            p(fb, s.bottom),
            p(fb, s.footing),
            p(wb, s.footing),
            p(t, s.crown),
            p(-t, s.crown),
            p(wf, s.footing),
            p(fa, s.footing),
        ]);
        out
    }

    /// How high the piece lying along `line` stands; `from` and `to` are
    /// how far along the whole path it starts and ends, 0 to 1.
    fn leg(&self, model: &Model, line: &[DVec2], (from, to): (f64, f64)) -> Leg {
        let base = crate::members::elevation(model, self.level) + self.base_offset;
        let fixed = |adrift| {
            let end = self.height_end.unwrap_or(self.height);
            let at = |t: f64| base + self.height + (end - self.height) * t;
            Leg {
                ground: base,
                crown: [at(from), at(to)],
                footing: base - self.embed,
                deep: self.height.max(end) + self.embed,
                adrift,
                wrong_side: false,
            }
        };
        let Some(above) = self.above else {
            return fixed(false);
        };
        let side = if self.high_left { 1.0 } else { -1.0 };
        let off = self.thickness / 2.0 + PROBE;
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        let (mut fall, mut read) = (0.0, 0.0_f64);
        for w in line.windows(2) {
            let n = (w[1] - w[0]).normalize_or_zero().perp() * side;
            // long straight pieces are read on their way too
            let k = (w[0].distance(w[1]) / 1.0).ceil().clamp(1.0, 50.0) as usize;
            for i in 0..=k {
                let p = w[0].lerp(w[1], i as f64 / k as f64);
                let behind = crate::chimneycheck::terrain_at(model, p + n * off);
                let front = crate::chimneycheck::terrain_at(model, p - n * off);
                high = behind.map_or(high, |z| high.max(z));
                low = front.map_or(low, |z| low.min(z));
                if let (Some(b), Some(f)) = (behind, front) {
                    // across the wall, not along it
                    fall += b - f;
                    read += 1.0;
                }
            }
        }
        let (l, h) = match (low < f64::MAX, high > f64::MIN) {
            (true, true) => (low, high),
            (true, false) => (low, low),
            (false, true) => (high, high),
            (false, false) => return fixed(true),
        };
        let footing = l.min(h) - self.embed;
        let crown = (l.max(h) + above).max(footing + LEAST);
        Leg {
            ground: l,
            crown: [crown; 2],
            footing,
            deep: crown - footing,
            adrift: false,
            wrong_side: fall < -0.02 * read,
        }
    }

    /// The path's pieces as short straight lines, with how high each
    /// stands.
    fn legs(&self, model: &Model) -> Vec<(Vec<DVec2>, Leg)> {
        let lines: Vec<Vec<DVec2>> = self
            .path()
            .pieces()
            .into_iter()
            .map(|(a, b, k)| crate::Curve::arc(a, b, k).points())
            .collect();
        let long = |l: &[DVec2]| l.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
        let whole = lines.iter().map(|l| long(l)).sum::<f64>().max(1e-9);
        let mut s = 0.0;
        lines
            .into_iter()
            .map(|line| {
                let from = s / whole;
                s += long(&line);
                let leg = self.leg(model, &line, (from, s / whole));
                (line, leg)
            })
            .collect()
    }

    /// The wall from end to end, a run for every stretch without a step.
    /// A closed one without any is a single run that ends where it starts.
    pub fn runs(&self, model: &Model) -> Vec<Vec<Station>> {
        self.runs_of(&self.legs(model))
    }

    fn runs_of(&self, legs: &[(Vec<DVec2>, Leg)]) -> Vec<Vec<Station>> {
        struct Seg {
            a: DVec2,
            b: DVec2,
            leg: usize,
            crown: [f64; 2],
        }
        let mut segs: Vec<Seg> = vec![];
        for (i, (line, leg)) in legs.iter().enumerate() {
            let n = (line.len() - 1).max(1) as f64;
            for (j, w) in line.windows(2).enumerate() {
                if w[0].distance(w[1]) < 1e-9 {
                    continue;
                }
                let at = |j: usize| leg.crown[0] + (leg.crown[1] - leg.crown[0]) * j as f64 / n;
                segs.push(Seg {
                    a: w[0],
                    b: w[1],
                    leg: i,
                    crown: [at(j), at(j + 1)],
                });
            }
        }
        let count = segs.len();
        let side = if self.high_left { 1.0 } else { -1.0 };
        let normal = |s: &Seg| (s.b - s.a).normalize().perp() * side;
        // the mitre where segment `i` ends and the next one starts
        let mitre = |i: usize| {
            let n = normal(&segs[i]);
            if i + 1 == count && !self.closed {
                return n;
            }
            let m = normal(&segs[(i + 1) % count]);
            let way = (n + m) / (1.0 + n.dot(m)).max(1e-6);
            way.clamp_length_max(MITRE)
        };
        let station = |s: &Seg, end: usize, way: DVec2| {
            let l = &legs[s.leg].1;
            Station {
                at: [s.a, s.b][end],
                way,
                ground: l.ground,
                crown: s.crown[end],
                footing: l.footing,
                bottom: l.footing - self.footing,
                deep: l.deep,
            }
        };
        let mut runs: Vec<Vec<Station>> = vec![];
        for (i, s) in segs.iter().enumerate() {
            let way = match i {
                0 if !self.closed => normal(s),
                0 => mitre(count - 1),
                _ => mitre(i - 1),
            };
            let (a, b) = (station(s, 0, way), station(s, 1, mitre(i)));
            match runs.last_mut() {
                Some(r) if r.last().is_some_and(|l| level(l, &a)) => r.push(b),
                _ => runs.push(vec![a, b]),
            }
        }
        // a closed path's last run goes on into its first
        if self.closed && runs.len() > 1 {
            let on = match (runs.last().and_then(|r| r.last()), runs[0].first()) {
                (Some(l), Some(f)) => level(l, f),
                _ => false,
            };
            if on {
                let first = runs.remove(0);
                if let Some(l) = runs.last_mut() {
                    l.extend(first.into_iter().skip(1));
                }
            }
        }
        runs
    }

    /// Its body as flat faces, each turned out; the bodies of two runs
    /// touch at a step.
    pub fn body(&self, model: &Model) -> Vec<Vec<DVec3>> {
        self.runs(model)
            .iter()
            .flat_map(|r| self.run_body(r))
            .collect()
    }

    fn run_body(&self, run: &[Station]) -> Vec<Vec<DVec3>> {
        // a sloping crown is twisted at a corner's mitre: in short pieces
        // it is level across the wall
        let fine;
        let run = if slopes(run) {
            fine = finer(run, 0.5);
            &fine[..]
        } else {
            run
        };
        let (Some(first), Some(last)) = (run.first(), run.last()) else {
            return vec![];
        };
        let rings: Vec<Vec<DVec3>> = run
            .iter()
            .map(|s| {
                let mut r: Vec<DVec3> = self
                    .section(s)
                    .iter()
                    .map(|p| s.point(p.x).extend(p.y))
                    .collect();
                // seen along the path it then always runs one way round
                if !self.high_left {
                    r.reverse();
                }
                r
            })
            .collect();
        let mut out = vec![];
        let n = rings[0].len();
        for w in rings.windows(2) {
            for k in 0..n {
                let j = (k + 1) % n;
                let mut face = vec![w[0][k], w[0][j], w[1][j], w[1][k]];
                tidy(&mut face);
                if face.len() >= 3 {
                    out.push(face);
                }
            }
        }
        let round = run.len() > 2 && first.at.distance(last.at) < 1e-9 && level(first, last);
        if !(self.closed && round) {
            let mut a = rings[0].clone();
            a.reverse();
            tidy(&mut a);
            let mut b = rings[rings.len() - 1].clone();
            tidy(&mut b);
            out.extend([a, b]);
        }
        out
    }

    pub fn quantities(&self, model: &Model) -> RetainingQuantities {
        let legs = self.legs(model);
        let runs = self.runs_of(&legs);
        // the body's faces from one point: exact for its flat faces, the
        // caps split about their first corner add up whatever their shape
        let volume = runs
            .iter()
            .flat_map(|r| self.run_body(r))
            .map(|f| {
                let o = self.points[0].extend(0.0);
                f.windows(2)
                    .skip(1)
                    .map(|w| (f[0] - o).dot((w[0] - o).cross(w[1] - o)) / 6.0)
                    .sum::<f64>()
            })
            .sum();
        let face = runs
            .iter()
            .flat_map(|r| r.windows(2))
            .map(|w| {
                let at = |s: &Station, h: f64| {
                    let (f, _) = self.faces(h);
                    s.point(f).extend(s.crown - h)
                };
                let (a, b) = (&w[0], &w[1]);
                let q = [
                    at(a, a.crown - a.footing),
                    at(b, b.crown - b.footing),
                    at(b, 0.0),
                    at(a, 0.0),
                ];
                let tri = |a: DVec3, b: DVec3, c: DVec3| (b - a).cross(c - a).length() / 2.0;
                tri(q[0], q[1], q[2]) + tri(q[0], q[2], q[3])
            })
            .sum();
        let length = self
            .path()
            .pieces()
            .iter()
            .map(|(a, b, k)| match crate::Curve::arc(*a, *b, *k) {
                crate::Curve::Line(a, b) => a.distance(b),
                crate::Curve::Arc { radius, sweep, .. } => radius * sweep.abs(),
            })
            .sum();
        RetainingQuantities {
            length,
            face,
            volume,
        }
    }

    /// Where the footing lies in plan, a ring for every run (a closed one
    /// gives its outer and its inner edge).
    pub fn footing_outlines(&self, model: &Model) -> Vec<Vec<DVec2>> {
        self.runs(model)
            .iter()
            .flat_map(|r| {
                self.band(r, |s| {
                    let (a, b) = self.edges(s);
                    Some((a, b))
                })
            })
            .collect()
    }

    /// The stem as a plane at height `z` cuts it.
    pub fn stem_at(&self, model: &Model, z: f64) -> Vec<Vec<DVec2>> {
        self.stem(model, |s| {
            (z > s.footing && z < s.crown).then(|| self.faces(s.crown - z))
        })
    }

    /// The stem's crown where it lies under a plane at height `z`.
    pub fn crowns_under(&self, model: &Model, z: f64) -> Vec<Vec<DVec2>> {
        self.stem(model, |s| (s.crown <= z).then(|| self.faces(0.0)))
    }

    /// The stem between the two offsets `at` gives, where it gives them.
    pub fn stem(
        &self,
        model: &Model,
        at: impl Fn(&Station) -> Option<(f64, f64)>,
    ) -> Vec<Vec<DVec2>> {
        // a sloping crown passes the plane part-way: the run in pieces
        // short enough to show where
        self.runs(model)
            .iter()
            .flat_map(|r| {
                if slopes(r) {
                    self.band(&finer(r, 0.05), &at)
                } else {
                    self.band(r, &at)
                }
            })
            .collect()
    }

    /// The rings between two offsets along a run, where `at` gives them.
    fn band(
        &self,
        run: &[Station],
        at: impl Fn(&Station) -> Option<(f64, f64)>,
    ) -> Vec<Vec<DVec2>> {
        let mut out = vec![];
        let (mut a, mut b): (Vec<DVec2>, Vec<DVec2>) = (vec![], vec![]);
        let mut whole = true;
        let mut end = |a: &mut Vec<DVec2>, b: &mut Vec<DVec2>, whole: bool| {
            let round = whole && self.closed && a.len() > 2 && a[0].distance(a[a.len() - 1]) < 1e-9;
            // a straight edge is one line, whatever stations it passes
            straighten(a);
            straighten(b);
            if round {
                a.pop();
                b.pop();
                out.push(std::mem::take(a));
                out.push(std::mem::take(b));
            } else if a.len() > 1 {
                b.reverse();
                a.append(b);
                out.push(std::mem::take(a));
            }
            a.clear();
            b.clear();
        };
        for s in run {
            match at(s) {
                Some((f, k)) => {
                    a.push(s.point(f));
                    b.push(s.point(k));
                }
                None => {
                    whole = false;
                    end(&mut a, &mut b, false);
                }
            }
        }
        end(&mut a, &mut b, whole);
        out
    }

    /// From its lowest underside to its highest crown.
    pub fn span(&self, model: &Model) -> (f64, f64) {
        self.runs(model)
            .iter()
            .flatten()
            .fold((f64::MAX, f64::MIN), |(lo, hi), s| {
                (lo.min(s.bottom), hi.max(s.crown))
            })
    }

    /// Lay its side the way the terrain falls, when it follows one.
    pub fn take_side(&mut self, model: &Model) {
        if self.above.is_none() {
            return;
        }
        let wrong = |w: &RetainingWall| w.legs(model).iter().filter(|l| l.1.wrong_side).count();
        let mut other = self.clone();
        other.high_left = !self.high_left;
        if wrong(&other) < wrong(self) {
            self.high_left = other.high_left;
        }
    }

    /// What is off about it, to say by it.
    pub fn problems(&self, model: &Model) -> Vec<&'static str> {
        let mut out = vec![];
        let legs = self.legs(model);
        if legs.iter().any(|l| l.1.adrift) {
            out.push("There is no terrain under some of it: it stands at its own heights there.");
        }
        if legs.iter().any(|l| l.1.wrong_side) {
            out.push("The terrain behind it is lower than in front: flip its sides.");
        }
        // two corners' mitres crossing over a short piece
        let folds = self.runs_of(&legs).iter().any(|r| {
            r.windows(2).any(|w| {
                let d = w[1].at - w[0].at;
                let (a, b) = self.edges(&w[0]);
                [a, b]
                    .iter()
                    .any(|o| (w[1].point(*o) - w[0].point(*o)).dot(d) <= 0.0)
            })
        });
        if folds {
            out.push(
                "A piece is too short, or an arc too tight, for the footing round its corner.",
            );
        }
        out
    }

    /// Put a point between point `i` and the next one.
    pub fn insert_point(&mut self, i: usize, mut p: DVec2) {
        let pieces = self.path().pieces();
        let Some((a, b, k)) = pieces.get(i).copied() else {
            return;
        };
        self.bulges = pieces.iter().map(|p| p.2).collect();
        // on an arc it is moved onto it, and both parts keep to it
        let (one, two) = if k == 0.0 {
            (0.0, 0.0)
        } else {
            match crate::Curve::arc(a, b, k) {
                crate::Curve::Arc {
                    center,
                    start,
                    sweep,
                    ..
                } => {
                    let mut t = (p - center).to_angle() - start;
                    let turn = std::f64::consts::TAU;
                    t = if sweep > 0.0 {
                        t.rem_euclid(turn)
                    } else {
                        t.rem_euclid(turn) - turn
                    };
                    let part = (t / sweep).clamp(0.05, 0.95);
                    p = crate::Curve::arc(a, b, k).at(part);
                    (
                        (sweep * part / 4.0).tan(),
                        (sweep * (1.0 - part) / 4.0).tan(),
                    )
                }
                crate::Curve::Line(..) => (0.0, 0.0),
            }
        };
        self.points.insert(i + 1, p);
        self.bulges[i] = one;
        self.bulges.insert(i + 1, two);
    }

    /// Take point `i` away; the pieces about it become one straight one.
    pub fn remove_point(&mut self, i: usize) {
        if i >= self.points.len() {
            return;
        }
        self.bulges.resize(self.path().pieces().len(), 0.0);
        self.points.remove(i);
        // the piece that led to it goes on to the next point, straight
        match i.checked_sub(1) {
            Some(before) if i < self.bulges.len() => {
                self.bulges.remove(i);
                self.bulges[before] = 0.0;
            }
            Some(_) => {
                self.bulges.pop();
            }
            None if self.bulges.is_empty() => {}
            None => {
                self.bulges.remove(0);
                if let (true, Some(last)) = (self.closed, self.bulges.last_mut()) {
                    *last = 0.0;
                }
            }
        }
    }

    /// The middle of piece `i` of its path.
    pub fn middle(&self, i: usize) -> Option<DVec2> {
        let (a, b, k) = self.path().pieces().get(i).copied()?;
        Some(crate::Curve::arc(a, b, k).at(0.5))
    }

    /// Bend piece `i` through `p`; straight again near its chord.
    pub fn bend(&mut self, i: usize, p: DVec2) {
        let pieces = self.path().pieces();
        let Some((a, b, _)) = pieces.get(i).copied() else {
            return;
        };
        self.bulges.resize(pieces.len(), 0.0);
        let far = (p - a).perp_dot((b - a).normalize_or_zero()).abs();
        self.bulges[i] = if far < 0.05 {
            0.0
        } else {
            // the middle keeps opposite its chord's middle
            let n = (b - a).normalize_or_zero().perp();
            let m = (a + b) / 2.0;
            crate::sketch::bulge_through(a, b, m + n * (p - m).dot(n)).clamp(-5.0, 5.0)
        };
    }

    /// Its grips and what each sets: the path's points, the middles of its
    /// pieces, the crown at its start (and end), and at the start the
    /// footing's two edges and its underside.
    pub fn grips(&self, model: &Model) -> Vec<(Grip, RetainingGrip)> {
        let runs = self.runs(model);
        let Some(first) = runs.first().and_then(|r| r.first()) else {
            return vec![];
        };
        let grip = |at: DVec3, how, what| (Grip { at, how }, what);
        // at the crown there: on the path a station lies on every point
        let crown = |p: DVec2| {
            runs.iter()
                .flatten()
                .filter(|s| s.at.distance(p) < 1e-6)
                .map(|s| s.crown)
                .fold(f64::MIN, f64::max)
        };
        let over = |p: DVec2| {
            Some(crown(p))
                .filter(|z| *z > f64::MIN)
                .unwrap_or(first.crown)
        };
        let mut out: Vec<_> = self
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| grip(p.extend(over(*p)), GripMove::Flat, RetainingGrip::Point(i)))
            .collect();
        for i in 0..self.path().pieces().len() {
            if let Some(m) = self.middle(i) {
                out.push(grip(
                    m.extend(over(self.points[i])),
                    GripMove::Flat,
                    RetainingGrip::Middle(i),
                ));
            }
        }
        // the heights beside the end, clear of the point's own grip
        let up = |s: &Station, z: f64, what| {
            let (f, _) = self.faces(s.crown - z);
            grip(s.point(f).extend(z), GripMove::Vertical, what)
        };
        out.push(up(first, first.crown, RetainingGrip::Crown));
        if let (Some(_), false, Some(l)) = (
            self.height_end.filter(|_| self.above.is_none()),
            self.closed,
            runs.last().and_then(|r| r.last()),
        ) {
            out.push(up(l, l.crown, RetainingGrip::CrownEnd));
        }
        let (a, b) = self.edges(first);
        let along = GripMove::Along(first.way.normalize_or_zero());
        for (w, what) in [(a, RetainingGrip::Toe), (b, RetainingGrip::Heel)] {
            out.push(grip(first.point(w).extend(first.footing), along, what));
        }
        out.push(up(first, first.bottom, RetainingGrip::Underside));
        out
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
        let round = |v: f64, s: f64| if s > 0.0 { (v / s).round() * s } else { v };
        let (g, what) = *self.grips(model).get(i).ok_or("no such handle")?;
        let across = match g.how {
            GripMove::Along(n) => d.truncate().dot(n),
            _ => 0.0,
        };
        let fine = step / 5.0;
        match what {
            RetainingGrip::Point(i) => self.points[i] = now,
            RetainingGrip::Middle(i) => self.bend(i, now),
            RetainingGrip::Crown => match &mut self.above {
                Some(a) => *a = round(*a + d.z, fine),
                None => self.height = round(self.height + d.z, fine).max(0.05),
            },
            RetainingGrip::CrownEnd => {
                let h = self.height_end.unwrap_or(self.height);
                self.height_end = Some(round(h + d.z, fine).max(0.05));
            }
            RetainingGrip::Toe => self.toe = round(self.toe - across, fine).max(0.0),
            RetainingGrip::Heel => self.heel = round(self.heel + across, fine).max(0.0),
            RetainingGrip::Underside => {
                self.footing = round(self.footing - d.z, fine).max(0.05);
            }
        }
        Ok(())
    }

    /// The other way round: the high ground on the other side.
    pub fn flip(&mut self) {
        self.high_left = !self.high_left;
    }
}

/// Do two places stand level with each other?
fn level(a: &Station, b: &Station) -> bool {
    a.levels()
        .iter()
        .zip(b.levels())
        .all(|(a, b)| (a - b).abs() < 1e-6)
}

/// Does its crown slope anywhere?
fn slopes(run: &[Station]) -> bool {
    run.windows(2)
        .any(|w| (w[0].crown - w[1].crown).abs() > 1e-9)
}

/// Drop the points of a line that lie straight between their neighbours.
fn straighten(line: &mut Vec<DVec2>) {
    let mut i = 1;
    while i + 1 < line.len() {
        let (a, b, c) = (line[i - 1], line[i], line[i + 1]);
        let d = (c - a).normalize_or_zero();
        if (b - a).perp_dot(d).abs() < 1e-7 && (b - a).dot(c - b) >= 0.0 {
            line.remove(i);
        } else {
            i += 1;
        }
    }
}

/// Drop the corners of a face that lie on the ones before.
fn tidy(face: &mut Vec<DVec3>) {
    face.dedup_by(|a, b| a.distance(*b) < 1e-9);
    while face.len() > 1 && face[0].distance(face[face.len() - 1]) < 1e-9 {
        face.pop();
    }
}

/// A run with more stations, `step` apart or so.
fn finer(run: &[Station], step: f64) -> Vec<Station> {
    let mut out = vec![];
    for w in run.windows(2) {
        let k = (w[0].at.distance(w[1].at) / step).ceil().clamp(1.0, 400.0) as usize;
        let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
        out.extend((0..k).map(|i| {
            let t = i as f64 / k as f64;
            let (a, b) = (&w[0], &w[1]);
            Station {
                at: a.at.lerp(b.at, t),
                way: a.way.lerp(b.way, t),
                ground: mix(a.ground, b.ground, t),
                crown: mix(a.crown, b.crown, t),
                footing: mix(a.footing, b.footing, t),
                bottom: mix(a.bottom, b.bottom, t),
                deep: mix(a.deep, b.deep, t),
            }
        }));
    }
    out.extend(run.last().copied());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, ElementKind, Level, Transaction};

    fn ground() -> (Model, ElementId) {
        let mut m = Model::new();
        let e = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 10.0,
                height: 3.0,
            }),
        );
        let id = e.id;
        Transaction::new("l").insert(e).apply(&mut m).unwrap();
        (m, id)
    }

    fn straight_wall(l: ElementId) -> RetainingWall {
        RetainingWall::new(l, DrawnPath::piece(DVec2::ZERO, DVec2::new(10.0, 0.0), 0.0))
    }

    /// Every edge of a body is passed once each way.
    fn closed(faces: &[Vec<DVec3>]) -> bool {
        let key = |p: DVec3| [p.x, p.y, p.z].map(|v| (v * 1e6).round() as i64);
        let mut edges = std::collections::HashMap::new();
        for f in faces {
            for i in 0..f.len() {
                let (a, b) = (key(f[i]), key(f[(i + 1) % f.len()]));
                *edges.entry((a, b)).or_insert(0) += 1;
                *edges.entry((b, a)).or_insert(0) -= 1;
            }
        }
        edges.values().all(|n| *n == 0)
    }

    #[test]
    fn its_section_is_an_l_and_its_concrete_counts() {
        let (m, l) = ground();
        let mut w = straight_wall(l);
        w.validate().unwrap();
        // the stem 1.3 m over the footing, the footing 0.8 x 0.3
        let q = w.quantities(&m);
        assert!((q.volume - 10.0 * (0.3 * 1.3 + 0.8 * 0.3)).abs() < 1e-9);
        assert!((q.face - 13.0).abs() < 1e-9 && (q.length - 10.0).abs() < 1e-9);
        let (lo, hi) = w.span(&m);
        assert!((lo - 9.4).abs() < 1e-9 && (hi - 11.0).abs() < 1e-9);
        // the footing runs back under the high ground, on the left
        let o = &w.footing_outlines(&m)[0];
        let (lo, hi) = o
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
        assert!((lo + 0.15).abs() < 1e-9 && (hi - 0.65).abs() < 1e-9);
        w.flip();
        assert!((w.quantities(&m).volume - q.volume).abs() < 1e-9);
        assert!(closed(&w.body(&m)));
        // a toe, a batter in front and a key
        w.toe = 0.2;
        w.front_batter = 10.0;
        (w.key_width, w.key_depth) = (0.3, 0.2);
        let more = 1.3 * 0.13 / 2.0 + (0.2 + 0.13) * 0.3 + 0.3 * 0.2;
        assert!((w.quantities(&m).volume - q.volume - 10.0 * more).abs() < 1e-9);
        assert!(closed(&w.body(&m)));
    }

    #[test]
    fn it_turns_corners_and_arcs_and_closes_up() {
        let (m, l) = ground();
        let p = |x: f64, y: f64| DVec2::new(x, y);
        for left in [true, false] {
            let mut w = RetainingWall::new(
                l,
                DrawnPath::open(vec![p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0)], vec![0.0; 2]),
            );
            w.high_left = left;
            w.height_end = Some(2.0);
            w.back_batter = 8.0;
            assert!(closed(&w.body(&m)) && w.runs(&m).len() == 1);
            assert!(w.quantities(&m).volume > 0.0);
            w.bulges = vec![0.0, 0.4];
            assert!(closed(&w.body(&m)) && w.quantities(&m).volume > 0.0);
            // round a square: the footing is a ring, 1.0 m2 of section
            // about its own middle line
            let mut w = RetainingWall::new(
                l,
                crate::drawpath::rectangle(p(0.0, 0.0), p(6.0, 4.0)).unwrap(),
            );
            w.high_left = left;
            w.validate().unwrap();
            assert!(closed(&w.body(&m)) && w.footing_outlines(&m).len() == 2);
            let s = if left { -1.0 } else { 1.0 };
            let stem = 20.0 * 0.3 * 1.3;
            let foot = (20.0 + s * 8.0 * 0.25) * 0.8 * 0.3;
            assert!((w.quantities(&m).volume - stem - foot).abs() < 1e-9);
        }
    }

    #[test]
    fn it_steps_with_the_terrain() {
        let (mut m, l) = ground();
        let p = |x: f64, y: f64| DVec2::new(x, y);
        // the ground rises 0.2 m a metre to the north, 0.1 to the east
        let z = |q: DVec2| 0.2 * q.y + 0.1 * q.x;
        let corners = [
            p(-20.0, -20.0),
            p(20.0, -20.0),
            p(20.0, 20.0),
            p(-20.0, 20.0),
        ];
        let site = crate::Site {
            level: l,
            form: crate::site::SiteForm::Terrain {
                boundary: corners.to_vec(),
                points: corners.iter().map(|q| q.extend(z(*q))).collect(),
                thickness: 1.0,
                top: 0.0,
                contour: 0.0,
            },
            material: None,
        };
        let e = Element::new("T", ElementKind::Site(site));
        let mut w = straight_wall(l);
        w.points = vec![p(0.0, 0.0), p(5.0, 0.0), p(10.0, 0.0)];
        w.above = Some(0.1);
        assert!(w.problems(&m)[0].starts_with("There is no terrain"));
        Transaction::new("t").insert(e).apply(&mut m).unwrap();
        assert!(w.problems(&m).is_empty(), "{:?}", w.problems(&m));
        let runs = w.runs(&m);
        assert_eq!(runs.len(), 2);
        // 0.65 m beside it, at the piece's far and near end
        let s = runs[0][0];
        assert!((s.crown - (10.0 + 0.5 + 0.13 + 0.1)).abs() < 0.01, "{s:?}");
        assert!((s.footing - (10.0 - 0.13 - 0.3)).abs() < 0.01, "{s:?}");
        assert!(closed(&w.body(&m)));
        w.flip();
        assert_eq!(w.problems(&m).len(), 1);
        w.take_side(&m);
        assert!(w.high_left);
    }

    #[test]
    fn its_points_come_and_go_and_its_grips_set_its_sizes() {
        let (m, l) = ground();
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let mut w = straight_wall(l);
        w.bend(0, p(5.0, -2.0));
        assert!((w.middle(0).unwrap() - p(5.0, -2.0)).length() < 1e-9);
        let long = w.quantities(&m).length;
        w.insert_point(0, p(5.0, -1.0));
        assert!((w.points[1] - p(5.0, -2.0)).length() < 1e-9);
        assert!((w.quantities(&m).length - long).abs() < 1e-6);
        w.remove_point(1);
        assert_eq!((w.points.len(), w.quantities(&m).length), (2, 10.0));
        let mut set = |what: RetainingGrip, d: DVec3| {
            let i = w.grips(&m).iter().position(|g| g.1 == what).unwrap();
            let at = w.grips(&m)[i].0.at + d;
            w.drag(&m, i, d, at.truncate(), 0.05).unwrap();
        };
        set(RetainingGrip::Heel, DVec3::Y * 0.4);
        set(RetainingGrip::Toe, DVec3::Y * -0.2);
        set(RetainingGrip::Crown, DVec3::Z * 0.5);
        set(RetainingGrip::Underside, DVec3::Z * -0.1);
        set(RetainingGrip::Point(1), DVec3::X * 2.0);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(near(w.heel, 0.9) && near(w.toe, 0.2) && near(w.height, 1.5));
        assert!(near(w.footing, 0.4) && near(w.points[1].x, 12.0));
        w.remove_point(0);
        assert!(w.validate().is_err());
    }
}
