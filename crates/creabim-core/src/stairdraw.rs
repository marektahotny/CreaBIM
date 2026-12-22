//! A stair of steps drawn by hand (George 2026-12-21): the nosing lines,
//! first to last, and the sides of each tread between them, so a stair
//! can have treads, landings and flights of any outline.
//!
//! The steps are kept from the stair's start along its direction, so they
//! go with it when it moves or turns. The risers share its rise equally,
//! as in every stair: a storey made higher makes them higher, and the
//! count stays as drawn.

use crate::members::Stair;
use crate::stairshape::StepPlan;
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// The steps of a stair, drawn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DrawnSteps {
    /// The nosing lines, first to last: left end, right end, looking up.
    pub nosings: Vec<[DVec2; 2]>,
    /// The treads between them, one fewer.
    pub treads: Vec<DrawnTread>,
}

/// A tread between two nosings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DrawnTread {
    /// Its corners along its left and right side, going up, between the
    /// nosings' ends.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<DVec2>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub right: Vec<DVec2>,
    /// A landing: its depth is no going.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub landing: bool,
}

/// Points closer than this are one.
const SAME: f64 = 1e-4;

fn mid(n: &[DVec2; 2]) -> DVec2 {
    (n[0] + n[1]) / 2.0
}

/// The corners of `poly` from its corner `a` to `b`, not by way of `not`.
fn way(poly: &[DVec2], a: DVec2, b: DVec2, not: [DVec2; 2]) -> Vec<DVec2> {
    let n = poly.len();
    if a.distance(b) < SAME {
        return vec![];
    }
    let Some(i) = (0..n).find(|i| poly[*i].distance(a) < SAME) else {
        return vec![];
    };
    for step in [1, n - 1] {
        let mut out = vec![];
        let mut k = (i + step) % n;
        while k != i {
            let p = poly[k];
            if p.distance(b) < SAME {
                return out;
            }
            if not.iter().any(|q| q.distance(p) < SAME) {
                break;
            }
            if p.distance(a) >= SAME {
                out.push(p);
            }
            k = (k + step) % n;
        }
    }
    vec![]
}

/// `line` with no more corners than it takes to stay within `off` of it.
fn thinned(line: &[DVec2], off: f64) -> Vec<DVec2> {
    let n = line.len();
    if n < 3 {
        return line.to_vec();
    }
    let (a, b) = (line[0], line[n - 1]);
    let d = (b - a).normalize_or_zero();
    let away = |p: DVec2| {
        if d == DVec2::ZERO {
            p.distance(a)
        } else {
            (p - a).perp_dot(d).abs()
        }
    };
    let (i, far) = (1..n - 1)
        .map(|i| (i, away(line[i])))
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .unwrap_or((0, 0.0));
    if far <= off {
        return vec![a, b];
    }
    let mut out = thinned(&line[..=i], off);
    out.pop();
    out.extend(thinned(&line[i..], off));
    out
}

impl DrawnSteps {
    /// The steps drawn as `lines` (the nosings), put in order from the end
    /// nearer the first one.
    pub fn from_lines(lines: &[[DVec2; 2]]) -> Option<DrawnSteps> {
        if lines.len() < 2 || lines.iter().any(|l| l[0].distance(l[1]) < 0.1) {
            return None;
        }
        // from a line to the nearest one left
        let chain = |from: usize| -> Option<(Vec<usize>, f64)> {
            let mut left: Vec<usize> = (0..lines.len()).filter(|i| *i != from).collect();
            let (mut out, mut sum) = (vec![from], 0.0);
            while !left.is_empty() {
                let at = mid(&lines[out[out.len() - 1]]);
                let k = (0..left.len()).min_by(|a, b| {
                    let d = |i: usize| mid(&lines[left[i]]).distance(at);
                    d(*a).total_cmp(&d(*b))
                })?;
                sum += mid(&lines[left[k]]).distance(at);
                out.push(left.remove(k));
            }
            Some((out, sum))
        };
        let mut order = (0..lines.len())
            .filter_map(chain)
            .min_by(|a, b| (a.1 + 1e-6).total_cmp(&b.1))?
            .0;
        // up from the end the first line drawn is nearer to
        let first = order.iter().position(|i| *i == 0)?;
        if first > order.len() - 1 - first {
            order.reverse();
        }
        let mut nosings: Vec<[DVec2; 2]> = order.iter().map(|i| lines[*i]).collect();
        // each line's left end on the left of the way up
        for i in 0..nosings.len() {
            let up = if i == 0 {
                mid(&nosings[1]) - mid(&nosings[0])
            } else {
                mid(&nosings[i]) - mid(&nosings[i - 1])
            };
            let across = nosings[i][0] - nosings[i][1];
            if i == 0 {
                if up.perp_dot(across) < 0.0 {
                    nosings[i].swap(0, 1);
                }
            } else {
                // the sides don't cross: each end goes to the nearer one
                let [a, b] = nosings[i - 1];
                let [p, q] = nosings[i];
                if a.distance(q) + b.distance(p) < a.distance(p) + b.distance(q) - 1e-9 {
                    nosings[i].swap(0, 1);
                }
            }
        }
        let treads = vec![DrawnTread::default(); nosings.len() - 1];
        Some(DrawnSteps { nosings, treads })
    }

    /// Tread `k`'s outline (from 0), its left side first.
    fn tread(&self, k: usize) -> Vec<DVec2> {
        let (a, b) = (self.nosings[k], self.nosings[k + 1]);
        let t = &self.treads[k];
        let mut out = vec![a[0]];
        out.extend(&t.left);
        out.push(b[0]);
        out.push(b[1]);
        out.extend(t.right.iter().rev());
        out.push(a[1]);
        out.dedup_by(|a, b| a.distance(*b) < SAME);
        if out.len() > 1 && out[0].distance(out[out.len() - 1]) < SAME {
            out.pop();
        }
        out
    }

    /// One side, first nosing to last, each point with how far up it is
    /// (in treads).
    fn side(&self, left: bool) -> Vec<(DVec2, f64)> {
        let e = usize::from(!left);
        let mut out = vec![(self.nosings[0][e], 0.0)];
        for (k, t) in self.treads.iter().enumerate() {
            let own = if left { &t.left } else { &t.right };
            let (a, b) = (self.nosings[k][e], self.nosings[k + 1][e]);
            let line: Vec<DVec2> = [a]
                .into_iter()
                .chain(own.iter().copied())
                .chain([b])
                .collect();
            let all: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
            let mut at = 0.0;
            for w in line.windows(2) {
                at += w[0].distance(w[1]);
                out.push((w[1], k as f64 + at / all.max(1e-9)));
            }
        }
        out
    }

    /// The walking line over tread `k`: from nosing to nosing through the
    /// middle, round a landing's turn.
    fn walk(&self, k: usize) -> Vec<DVec2> {
        let (a, b) = (self.nosings[k], self.nosings[k + 1]);
        let (p, q) = (mid(&a), mid(&b));
        let ahead = |n: [DVec2; 2]| -(n[0] - n[1]).normalize_or_zero().perp();
        let (d, e) = (ahead(a), ahead(b));
        if d.dot(e) > 0.7 || !self.treads[k].landing {
            return vec![p, q];
        }
        let det = d.perp_dot(e);
        if det.abs() > 0.3 {
            let t = (q - p).perp_dot(e) / det;
            if t > 0.0 {
                return vec![p, p + d * t, q];
            }
        }
        // back the way it came: along the middle of the landing
        let deep = self
            .tread(k)
            .iter()
            .map(|c| (*c - p).dot(d))
            .fold(0.0, f64::max)
            / 2.0;
        vec![p, p + d * deep, q - e * (deep - (q - p).dot(d)), q]
    }

    /// The shortest going (landings left out), the shortest nosing and the
    /// most risers between landings.
    pub fn sizes(&self) -> (f64, f64, u32) {
        let long = |k: usize| -> f64 { self.walk(k).windows(2).map(|w| w[0].distance(w[1])).sum() };
        let going = (0..self.treads.len())
            .filter(|k| !self.treads[*k].landing)
            .map(long)
            .fold(f64::MAX, f64::min);
        let width = self
            .nosings
            .iter()
            .map(|n| n[0].distance(n[1]))
            .fold(f64::MAX, f64::min);
        let (mut most, mut run) = (1, 1);
        for t in &self.treads {
            run = if t.landing { 1 } else { run + 1 };
            most = most.max(run);
        }
        (if going < f64::MAX { going } else { 0.0 }, width, most)
    }

    /// Every corner once: the nosings' ends and the sides' corners.
    pub fn points(&self) -> Vec<DVec2> {
        let mut out: Vec<DVec2> = vec![];
        let all = self.nosings.iter().flatten().chain(
            self.treads
                .iter()
                .flat_map(|t| t.left.iter().chain(&t.right)),
        );
        for p in all {
            if !out.iter().any(|q| q.distance(*p) < SAME) {
                out.push(*p);
            }
        }
        out
    }

    /// How many risers up each of [`DrawnSteps::points`] first is.
    pub fn heights(&self) -> Vec<f64> {
        self.points()
            .into_iter()
            .map(|p| {
                let has = |k: &usize| {
                    let t = &self.treads[*k];
                    self.nosings[*k]
                        .iter()
                        .chain(&t.left)
                        .chain(&t.right)
                        .any(|q| q.distance(p) < SAME)
                };
                let k = (0..self.treads.len()).find(has);
                k.map_or(self.nosings.len(), |k| k + 1) as f64
            })
            .collect()
    }

    /// Corner `i` of [`DrawnSteps::points`] put at `to`, for every step
    /// that has it.
    pub fn move_point(&mut self, i: usize, to: DVec2) {
        let Some(at) = self.points().get(i).copied() else {
            return;
        };
        let all = self.nosings.iter_mut().flatten().chain(
            self.treads
                .iter_mut()
                .flat_map(|t| t.left.iter_mut().chain(&mut t.right)),
        );
        for p in all {
            if p.distance(at) < SAME {
                *p = to;
            }
        }
    }

    /// A nosing across the middle of tread `k`: two steps of one.
    pub fn split(&mut self, k: usize) {
        if k >= self.treads.len() {
            return;
        }
        let t = std::mem::take(&mut self.treads[k]);
        let (a, b) = (self.nosings[k], self.nosings[k + 1]);
        let half = |own: &[DVec2], a: DVec2, b: DVec2| -> (Vec<DVec2>, DVec2, Vec<DVec2>) {
            let line: Vec<DVec2> = [a]
                .into_iter()
                .chain(own.iter().copied())
                .chain([b])
                .collect();
            let all: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
            let mut at = 0.0;
            for (i, w) in line.windows(2).enumerate() {
                let l = w[0].distance(w[1]);
                if at + l >= all / 2.0 - 1e-9 {
                    let p = w[0].lerp(w[1], (all / 2.0 - at) / l.max(1e-9));
                    return (
                        line[1..=i].to_vec(),
                        p,
                        line[i + 1..line.len() - 1].to_vec(),
                    );
                }
                at += l;
            }
            (vec![], b, vec![])
        };
        let (l0, l, l1) = half(&t.left, a[0], b[0]);
        let (r0, r, r1) = half(&t.right, a[1], b[1]);
        self.nosings.insert(k + 1, [l, r]);
        self.treads[k] = DrawnTread {
            left: l0,
            right: r0,
            landing: t.landing,
        };
        self.treads.insert(
            k + 1,
            DrawnTread {
                left: l1,
                right: r1,
                landing: false,
            },
        );
    }

    /// Nosing `k` taken out: the treads either side of it one; its ends
    /// stay their corners. The first and the last take their tread along.
    pub fn remove(&mut self, k: usize) -> bool {
        let n = self.nosings.len();
        if n < 3 || k >= n {
            return false;
        }
        let [l, r] = self.nosings.remove(k);
        if k == 0 || k == n - 1 {
            self.treads.remove(k.min(n - 2));
            return true;
        }
        let after = self.treads.remove(k);
        let t = &mut self.treads[k - 1];
        let join = |own: &mut Vec<DVec2>, p: DVec2, more: Vec<DVec2>, a: DVec2, b: DVec2| {
            // a corner in line with its neighbours is none
            let before = own.last().copied().unwrap_or(a);
            let next = more.first().copied().unwrap_or(b);
            let d = (next - before).normalize_or_zero();
            if (p - before).perp_dot(d).abs() > 1e-3 {
                own.push(p);
            }
            own.extend(more);
        };
        let (a, b) = (self.nosings[k - 1], self.nosings[k]);
        join(&mut t.left, l, after.left, a[0], b[0]);
        join(&mut t.right, r, after.right, a[1], b[1]);
        t.landing |= after.landing;
        true
    }

    /// A corner in the middle of tread `k`'s longest piece on one side.
    pub fn add_corner(&mut self, k: usize, left: bool) {
        if k >= self.treads.len() {
            return;
        }
        let e = usize::from(!left);
        let (a, b) = (self.nosings[k][e], self.nosings[k + 1][e]);
        let t = &mut self.treads[k];
        let own = if left { &mut t.left } else { &mut t.right };
        let line: Vec<DVec2> = [a]
            .into_iter()
            .chain(own.iter().copied())
            .chain([b])
            .collect();
        let i = (0..line.len() - 1)
            .max_by(|x, y| {
                let l = |i: usize| line[i].distance(line[i + 1]);
                l(*x).total_cmp(&l(*y))
            })
            .unwrap_or(0);
        own.insert(i, (line[i] + line[i + 1]) / 2.0);
    }

    /// Tread `k`'s sides straight from nosing to nosing.
    pub fn straighten(&mut self, k: usize) {
        if let Some(t) = self.treads.get_mut(k) {
            t.left.clear();
            t.right.clear();
        }
    }

    /// Left and right changed over, as in a mirror.
    pub(crate) fn mirror(&mut self) {
        let flip = |p: DVec2| DVec2::new(p.x, -p.y);
        for n in &mut self.nosings {
            *n = [flip(n[1]), flip(n[0])];
        }
        for t in &mut self.treads {
            std::mem::swap(&mut t.left, &mut t.right);
            for p in t.left.iter_mut().chain(&mut t.right) {
                *p = flip(*p);
            }
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.nosings.len() < 2 || self.treads.len() + 1 != self.nosings.len() {
            return Err("a drawn stair needs at least two nosings".into());
        }
        if self.points().iter().any(|p| !p.is_finite()) {
            return Err("a drawn stair's points must be finite".into());
        }
        if self.nosings.iter().any(|n| n[0].distance(n[1]) < 0.05) {
            return Err("a drawn step's nosing is too short".into());
        }
        for k in 0..self.treads.len() {
            let t = self.tread(k);
            if t.len() < 3 || crate::polygon::signed_area2(&t).abs() < 2e-3 {
                return Err("a drawn step has no tread".into());
            }
        }
        Ok(())
    }
}

impl Stair {
    /// From its start along its direction to the model.
    pub fn step_to_model(&self, p: DVec2) -> DVec2 {
        let d = self.dir();
        self.start + d * p.x + d.perp() * p.y
    }

    pub fn step_to_local(&self, p: DVec2) -> DVec2 {
        let (d, q) = (self.dir(), p - self.start);
        DVec2::new(q.dot(d), q.dot(d.perp()))
    }

    /// Its steps as laid out now made drawn ones, to edit one by one.
    pub fn take_steps(&mut self, rise: f64) {
        if self.drawn.is_some() || self.ramp.is_some() {
            return;
        }
        let mut out = DrawnSteps::default();
        // between two nosings, along the sides of the outline they are on
        let between = |poly: &[DVec2], a: [DVec2; 2], b: [DVec2; 2], landing: bool| {
            let side = |e: usize| {
                let w = way(poly, a[e], b[e], [a[1 - e], b[1 - e]]);
                let line: Vec<DVec2> = [a[e]].into_iter().chain(w).chain([b[e]]).collect();
                let line = thinned(&line, 0.002);
                line[1..line.len() - 1].to_vec()
            };
            DrawnTread {
                left: side(0),
                right: side(1),
                landing,
            }
        };
        if self.by_steps() {
            let sp = self.step_plan(rise);
            out.nosings = sp
                .nosings
                .iter()
                .map(|[i, o]| if sp.left { [*i, *o] } else { [*o, *i] })
                .collect();
            for (k, t) in sp.treads.iter().enumerate() {
                let t = between(t, out.nosings[k], out.nosings[k + 1], false);
                out.treads.push(t);
            }
        } else {
            let lay = self.layout(rise);
            for (i, f) in lay.flights.iter().enumerate() {
                let n = f.dir.perp() * self.width / 2.0;
                for k in 0..f.risers {
                    let c = f.start + f.dir * (f64::from(k) * self.tread);
                    let new = [c + n, c - n];
                    if let Some(last) = out.nosings.last().copied() {
                        let turn = lay.landing.as_ref().filter(|_| i > 0 && k == 0);
                        out.treads.push(match turn {
                            Some((poly, _)) => between(&with(poly, last, new), last, new, true),
                            None => DrawnTread::default(),
                        });
                    }
                    out.nosings.push(new);
                }
            }
        }
        if out.nosings.len() < 2 {
            return;
        }
        for p in out.nosings.iter_mut().flatten().chain(
            out.treads
                .iter_mut()
                .flat_map(|t| t.left.iter_mut().chain(&mut t.right)),
        ) {
            *p = self.step_to_local(*p);
        }
        self.drawn = Some(Box::new(out));
        self.follow_steps();
    }

    /// Its width, going and riser count as its drawn steps have them, for
    /// what checks or counts by them.
    pub fn follow_steps(&mut self) {
        let Some(d) = &self.drawn else { return };
        let (going, width, _) = d.sizes();
        if going > 1e-3 {
            self.tread = going;
        }
        self.width = width;
    }

    /// The tread-by-tread layout of its drawn steps.
    pub(crate) fn drawn_plan(&self, d: &DrawnSteps, rise: f64) -> StepPlan {
        let m = |p: DVec2| self.step_to_model(p);
        let n = d.nosings.len();
        let side = |left: bool| -> Vec<DVec2> {
            let mut s: Vec<DVec2> = d.side(left).into_iter().map(|x| m(x.0)).collect();
            s.dedup_by(|a, b| a.distance(*b) < 1e-9);
            s
        };
        let long = |own: &[DVec2], a: DVec2, b: DVec2| -> f64 {
            let line: Vec<DVec2> = [a]
                .into_iter()
                .chain(own.iter().copied())
                .chain([b])
                .collect();
            line.windows(2).map(|w| w[0].distance(w[1])).sum()
        };
        let mut walk: Vec<DVec2> = (0..n - 1).flat_map(|k| d.walk(k)).map(m).collect();
        walk.dedup_by(|a, b| a.distance(*b) < 1e-9);
        StepPlan {
            risers: n as u32,
            riser: rise / n as f64,
            nosings: d.nosings.iter().map(|x| x.map(m)).collect(),
            treads: (0..n - 1)
                .map(|k| {
                    let mut t: Vec<DVec2> = d.tread(k).into_iter().map(m).collect();
                    if crate::polygon::signed_area2(&t) < 0.0 {
                        t.reverse();
                    }
                    t
                })
                .collect(),
            narrow: (0..n - 1)
                .map(|k| {
                    let (a, b, t) = (d.nosings[k], d.nosings[k + 1], &d.treads[k]);
                    if t.landing {
                        return self.tread;
                    }
                    long(&t.left, a[0], b[0]).min(long(&t.right, a[1], b[1]))
                })
                .collect(),
            going: self.tread,
            inner: side(true),
            outer: side(false),
            walk,
            left: true,
        }
    }

    /// The path along one side of drawn steps, over the nosings.
    pub(crate) fn drawn_side(
        &self,
        d: &DrawnSteps,
        rise: f64,
        left: bool,
        inset: f64,
    ) -> Vec<DVec3> {
        let r = rise / d.nosings.len() as f64;
        let mut line = d.side(left);
        line.dedup_by(|a, b| a.0.distance(b.0) < SAME);
        let n = line.len();
        let into = |a: DVec2, b: DVec2| {
            let p = (b - a).normalize_or_zero().perp();
            if left {
                -p
            } else {
                p
            }
        };
        (0..n)
            .map(|i| {
                let (p, up) = line[i];
                let before = (i > 0).then(|| into(line[i - 1].0, p));
                let after = (i + 1 < n).then(|| into(p, line[i + 1].0));
                // mitred at its corners
                let by = match (before, after) {
                    (Some(a), Some(b)) => {
                        let k = 1.0 + a.dot(b);
                        if k < 0.2 {
                            a
                        } else {
                            (a + b) / k
                        }
                    }
                    (a, b) => a.or(b).unwrap_or_default(),
                };
                self.step_to_model(p + by * inset).extend((up + 1.0) * r)
            })
            .collect()
    }

    /// The walking line of drawn steps with the pitch line's height over
    /// it, about every 10 cm, and which of its points are nosings.
    pub fn drawn_pitch(&self, rise: f64) -> Option<Vec<(DVec2, f64, bool)>> {
        let d = self.drawn.as_ref()?;
        let r = rise / d.nosings.len() as f64;
        let mut out = vec![];
        for k in 0..d.treads.len() {
            let line = d.walk(k);
            let all: f64 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
            let mut at = 0.0;
            for w in line.windows(2) {
                let l = w[0].distance(w[1]);
                let steps = (l / 0.1).ceil().max(1.0) as usize;
                for i in 0..steps {
                    let t = i as f64 / steps as f64;
                    let up = (at + l * t) / all.max(1e-9);
                    let p = self.step_to_model(w[0].lerp(w[1], t));
                    out.push((p, (k as f64 + 1.0 + up) * r, at + l * t < 1e-9));
                }
                at += l;
            }
        }
        let last = d.nosings.last()?;
        out.push((self.step_to_model(mid(last)), rise, true));
        Some(out)
    }
}

/// Outline `poly` with the ends of the nosings on it as its corners.
fn with(poly: &[DVec2], a: [DVec2; 2], b: [DVec2; 2]) -> Vec<DVec2> {
    let mut out = poly.to_vec();
    for p in a.into_iter().chain(b) {
        if out.iter().any(|q| q.distance(p) < SAME) {
            continue;
        }
        let n = out.len();
        let on = (0..n).find(|&i| {
            let (s, d) = (out[i], out[(i + 1) % n] - out[i]);
            let t = ((p - s).dot(d) / d.length_squared().max(1e-18)).clamp(0.0, 1.0);
            p.distance(s + d * t) < SAME
        });
        if let Some(i) = on {
            out.insert(i + 1, p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::members::{Landing, StairShape};
    use crate::ElementId;

    fn turned(shape: StairShape, winders: bool) -> Stair {
        let mut s = Stair::new(ElementId::new(), DVec2::new(2.0, 1.0), 30.0);
        s.shape = shape;
        s.winders = winders;
        s.well = 0.2;
        s.landing = Some(Landing {
            after: 8,
            left: false,
        });
        s
    }

    #[test]
    fn steps_taken_over_are_the_same_stair() {
        for (shape, winders) in [
            (StairShape::Straight, false),
            (StairShape::L, false),
            (StairShape::U, false),
            (StairShape::L, true),
            (StairShape::U, true),
        ] {
            let mut s = turned(shape, winders);
            if shape == StairShape::Straight {
                s.landing = None;
            }
            let (was, risers) = (s.nosing_lines(2.88), s.layout(2.88).risers);
            let mut area: f64 = s
                .flight_outlines(2.88)
                .iter()
                .map(|p| crate::polygon::signed_area2(p).abs() / 2.0)
                .sum();
            if let Some((l, _)) = s.layout(2.88).landing {
                area += crate::polygon::signed_area2(&l).abs() / 2.0;
            }
            s.take_steps(2.88);
            let d = s.drawn.as_ref().unwrap();
            assert!(d.validate().is_ok(), "{shape:?} {:?}", d.validate());
            assert_eq!(s.layout(2.88).risers, risers);
            let now = s.nosing_lines(2.88);
            assert_eq!(now.len(), was.len());
            for (a, b) in now.iter().zip(&was) {
                assert!(mid(a).distance(mid(b)) < 1e-9);
            }
            let sum: f64 = s
                .flight_outlines(2.88)
                .iter()
                .map(|p| crate::polygon::signed_area2(p).abs() / 2.0)
                .sum();
            assert!((sum - area).abs() < 0.02, "{shape:?} {sum} {area}");
        }
    }

    #[test]
    fn a_landing_takes_any_outline_and_steps_come_and_go() {
        let mut s = turned(StairShape::L, false);
        s.take_steps(2.88);
        let n = s.layout(2.88).risers;
        let mut d = s.drawn.clone().unwrap();
        let k = d.treads.iter().position(|t| t.landing).unwrap();
        assert_eq!(k, 7);
        assert!(!d.treads[k].left.is_empty());
        // its corner pushed out
        let corner = d.treads[k].left[0];
        let i = d
            .points()
            .iter()
            .position(|p| p.distance(corner) < 1e-9)
            .unwrap();
        d.move_point(i, corner + DVec2::new(0.4, 0.3));
        assert!(d.treads[k].left[0].distance(corner) > 0.4);
        d.add_corner(k, true);
        assert_eq!(d.sizes().2, 8);
        d.split(2);
        assert_eq!(d.nosings.len(), n as usize + 1);
        assert!(d.remove(3) && d.treads[2].left.is_empty());
        assert_eq!(d.nosings.len(), n as usize);
        assert!(d.validate().is_ok());
        s.drawn = Some(d);
        s.follow_steps();
        // equal risers, whatever the count
        let sp = s.step_plan(2.88);
        assert!((sp.riser - 2.88 / f64::from(n)).abs() < 1e-9);
        // the rail goes round the landing at the landing's height
        let path = s.side_path(2.88, true, 0.05);
        assert!((path[path.len() - 1].z - 2.88).abs() < 1e-9);
        assert!(path.windows(2).all(|w| w[1].z >= w[0].z - 1e-9));
    }

    #[test]
    fn lines_drawn_any_way_round_become_steps_in_order() {
        let l = |x: f64, swap: bool| {
            let (a, b) = (DVec2::new(x, 0.0), DVec2::new(x + 0.1, 1.0));
            if swap {
                [b, a]
            } else {
                [a, b]
            }
        };
        let d = DrawnSteps::from_lines(&[l(0.0, false), l(0.6, true), l(0.3, true), l(0.9, false)])
            .unwrap();
        let xs: Vec<f64> = d.nosings.iter().map(|n| n[1].x).collect();
        assert_eq!(xs, vec![0.0, 0.3, 0.6, 0.9]);
        assert!(d.nosings.iter().all(|n| n[0].y > n[1].y));
        assert!((d.sizes().0 - 0.3).abs() < 1e-9);
    }
}
