//! Ramps (rampy, George 2026-12-22): a [`Stair`] that climbs by a slope,
//! laid out in flights with landings between them, straight, turning a
//! corner or going back and forth. The forms, what sets them and the values
//! a new one starts with are after Lapin BIM's ramps (MIT License,
//! Copyright (c) 2026 Ciuntuc BIM Studio S.R.L.).

use crate::members::{Flight, Stair, StairLayout, RAMP_SLOPE};
use glam::DVec2;
use serde::{Deserialize, Serialize};

/// How a ramp lies in plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RampShape {
    /// One flight, however long.
    Straight,
    /// Straight on, a landing after each longest flight.
    #[default]
    Landings,
    /// Two flights round a corner.
    L,
    /// Back and forth, each flight beside the one before.
    Switchback,
}

impl RampShape {
    pub const ALL: [Self; 4] = [Self::Straight, Self::Landings, Self::L, Self::Switchback];

    pub fn label(self) -> &'static str {
        match self {
            Self::Straight => "ramp\u{4}Straight",
            Self::Landings => "Straight, with landings",
            Self::L => "L shape",
            Self::Switchback => "Back and forth",
        }
    }

    /// Does it turn?
    pub fn turns(self) -> bool {
        matches!(self, Self::L | Self::Switchback)
    }
}

/// What a ramp has over a stair.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RampPlan {
    #[serde(default)]
    pub shape: RampShape,
    /// The longest flight, in plan; longer, the ramp is split.
    pub max_run: f64,
    /// The landings' length along the ramp (a corner's is its width).
    pub landing: f64,
    /// Between the flights of one going back and forth.
    pub gap: f64,
    /// It turns to the left going up (else right).
    pub left: bool,
    /// Solid down to its foot, not a slab of its thickness.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub solid: bool,
    /// The steepest it may be, rise over run; steeper is pointed out.
    pub max_slope: f64,
}

impl Default for RampPlan {
    fn default() -> Self {
        Self {
            shape: RampShape::Landings,
            max_run: 9.0,
            landing: 1.5,
            gap: 0.2,
            left: true,
            solid: false,
            max_slope: RAMP_SLOPE,
        }
    }
}

/// The steepest and the gentlest ramp drawn.
const SLOPES: (f64, f64) = (0.005, 0.5);

/// A ramp is never laid out in more flights than this.
const MOST_FLIGHTS: f64 = 200.0;

impl Stair {
    /// Its slope as laid out, for a ramp.
    pub fn ramp_slope(&self) -> Option<f64> {
        self.ramp
            .filter(|s| *s > 1e-6)
            .map(|s| s.clamp(SLOPES.0, SLOPES.1))
    }

    /// The finish over a ramp's concrete, m (an older ramp has none).
    pub fn ramp_finish_t(&self) -> f64 {
        match self.ramp_plan {
            Some(_) => self.tread_t(),
            None => 0.0,
        }
    }

    /// Its slab's thickness measured upright.
    fn ramp_upright(&self, slope: f64) -> f64 {
        self.waist * (1.0 + slope * slope).sqrt()
    }

    /// A ramp of `slope` climbing `rise`, laid out.
    pub(crate) fn ramp_layout(&self, rise: f64, slope: f64) -> StairLayout {
        let plan = self.ramp_plan;
        let shape = plan.map_or(RampShape::Straight, |p| p.shape);
        let plan = plan.unwrap_or_default();
        let run = rise / slope;
        let split = (run / plan.max_run.max(0.5) - 1e-9)
            .ceil()
            .clamp(1.0, MOST_FLIGHTS) as u32;
        let n = match shape {
            RampShape::Straight => 1,
            RampShape::Landings => split,
            RampShape::L => 2,
            RampShape::Switchback => split.max(2),
        };
        let (length, step) = (run / f64::from(n), rise / f64::from(n));
        let (w, land) = (self.width, plan.landing.max(0.05));
        let first = self.dir();
        // the side it turns to, the same in the drawing for every turn
        let side = if plan.left {
            first.perp()
        } else {
            -first.perp()
        };
        let (mut at, mut dir) = (self.start, first);
        let mut flights = Vec::new();
        let mut landings = Vec::new();
        for i in 0..n {
            let f = Flight {
                start: at,
                dir,
                risers: 1,
                z0: f64::from(i) * step,
                length: Some(length),
            };
            flights.push(f);
            if i + 1 == n {
                break;
            }
            let end = f.end(0.0);
            // from the flight's near edge to its far one, or right across
            // to the next flight's
            let near = -side * w / 2.0;
            let far = match shape {
                RampShape::Switchback => side * (w * 1.5 + plan.gap.max(0.0)),
                _ => side * w / 2.0,
            };
            let deep = dir * if shape == RampShape::L { w } else { land };
            let mut o = vec![end + near, end + deep + near, end + deep + far, end + far];
            if crate::polygon::signed_area2(&o) < 0.0 {
                o.reverse();
            }
            landings.push((o, f64::from(i + 1) * step));
            match shape {
                RampShape::L => {
                    at = end + (dir + side) * (w / 2.0);
                    dir = side;
                }
                RampShape::Switchback => {
                    at = end + side * (w + plan.gap.max(0.0));
                    dir = -dir;
                }
                _ => at = end + deep,
            }
        }
        StairLayout {
            risers: n,
            riser: step,
            flights,
            landings,
        }
    }

    /// How far a landing or a turn after a ramp's flight goes on past it.
    pub(crate) fn ramp_turn_depth(&self) -> f64 {
        match self.ramp_plan {
            Some(p) if p.shape == RampShape::Switchback => p.landing.max(0.05),
            _ => self.width,
        }
    }

    /// One flight of a ramp from the side, (along, up) from its foot which
    /// stands `z0` above the ramp's: its concrete and the finish over it.
    pub fn ramp_profiles(&self, len: f64, rise: f64, z0: f64) -> (Vec<DVec2>, Vec<DVec2>) {
        let k = rise / len.max(1e-9);
        let t = self.ramp_finish_t();
        let solid = self.ramp_plan.is_some_and(|p| p.solid);
        let under = if solid {
            f64::INFINITY
        } else {
            self.ramp_upright(k)
        };
        (band(len, k, z0, t, t + under), band(len, k, z0, 0.0, t))
    }

    /// The thickness of a ramp's landing `z` above its foot, its finish
    /// left out.
    pub fn ramp_landing_t(&self, slope: f64, z: f64) -> f64 {
        let most = (z - self.ramp_finish_t()).max(0.02);
        if self.ramp_plan.is_some_and(|p| p.solid) {
            most
        } else {
            self.ramp_upright(slope).min(most)
        }
    }

    /// A ramp's take-off: its length in plan with its landings, its area in
    /// plan and its concrete.
    pub fn ramp_quantities(&self, rise: f64) -> (f64, f64, f64) {
        let lay = self.layout(rise);
        let area = |p: &[DVec2]| crate::polygon::signed_area2(p).abs() / 2.0;
        let (mut length, mut plan, mut volume) = (0.0, 0.0, 0.0);
        for f in &lay.flights {
            let l = f.run(self.tread);
            length += l;
            plan += l * self.width;
            volume += area(&self.ramp_profiles(l, lay.riser, f.z0).0) * self.width;
        }
        let slope = self.ramp_slope().unwrap_or_default();
        for (o, z) in &lay.landings {
            length += area(o) / self.width.max(1e-6);
            plan += area(o);
            volume += area(o) * self.ramp_landing_t(slope, *z);
        }
        (length, plan, volume)
    }

    /// What a ramp breaks of its own limits, in words.
    pub fn ramp_problems(&self, rise: f64) -> Vec<&'static str> {
        let (Some(slope), Some(p)) = (self.ramp_slope(), self.ramp_plan) else {
            return vec![];
        };
        let lay = self.layout(rise);
        let mut out = vec![];
        if slope > p.max_slope + 1e-6 {
            out.push("The ramp is steeper than its steepest slope.");
        }
        if lay
            .flights
            .iter()
            .any(|f| f.run(self.tread) > p.max_run + 1e-6)
        {
            out.push("A flight is longer than the longest flight; give the ramp landings.");
        }
        if !lay.landings.is_empty()
            && p.shape != RampShape::L
            && p.landing < self.width.min(1.5) - 1e-6
        {
            out.push("The landings are shorter than the ramp is wide.");
        }
        out
    }

    /// Moved so that its top end is at `top`, climbing towards `dir` there:
    /// a ramp down from a porch.
    pub fn ramp_from_top(&mut self, top: DVec2, dir: DVec2, rise: f64) {
        let last = |s: &Self| {
            s.layout(rise)
                .flights
                .last()
                .map(|f| (f.end(s.tread), f.dir))
        };
        if let Some((_, d)) = last(self) {
            let turn = dir.to_angle() - d.to_angle();
            self.direction = (self.direction + turn.to_degrees()).rem_euclid(360.0);
        }
        if let Some((end, _)) = last(self) {
            self.start += top - end;
        }
    }

    /// The slope that makes the first flight `by` longer, climbing `rise`.
    pub(crate) fn ramp_stretch(&mut self, rise: f64, by: f64) {
        let lay = self.layout(rise);
        let shape = self.ramp_plan.map_or(RampShape::Straight, |p| p.shape);
        // one that turns is held by the end of its first flight, a straight
        // one by its top end
        let run = if shape.turns() {
            let one = lay.flights[0].run(self.tread) + by;
            let most = self
                .ramp_plan
                .filter(|_| shape == RampShape::Switchback)
                .map_or(f64::INFINITY, |p| p.max_run);
            one.min(most) * lay.flights.len() as f64
        } else {
            lay.flights.iter().map(|f| f.run(self.tread)).sum::<f64>() + by
        };
        self.ramp = Some((rise / run.max(0.05)).clamp(SLOPES.0, SLOPES.1));
    }
}

/// The band between `a` and `b` under a flight's top line (rise `k` a
/// metre), nothing below the ramp's foot `z0` under the flight's.
fn band(len: f64, k: f64, z0: f64, a: f64, b: f64) -> Vec<DVec2> {
    let foot = -z0;
    let top = |u: f64| (k * u - a).max(foot);
    let under = |u: f64| (k * u - b).max(foot);
    // where its top leaves the ground, and its underside
    let u0 = ((foot + a) / k.max(1e-9)).clamp(0.0, len);
    let u1 = ((foot + b) / k.max(1e-9)).clamp(u0, len);
    let mut out: Vec<DVec2> = [
        DVec2::new(u0, under(u0)),
        DVec2::new(u1, under(u1)),
        DVec2::new(len, under(len)),
        DVec2::new(len, top(len)),
        DVec2::new(u0, top(u0)),
    ]
    .to_vec();
    out.dedup_by(|x, y| x.distance(*y) < 1e-9);
    if out.len() > 1 && out[0].distance(out[out.len() - 1]) < 1e-9 {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElementId;

    fn ramp(shape: RampShape, slope: f64) -> Stair {
        let mut s = Stair::new_ramp(ElementId::new(), DVec2::ZERO, 0.0);
        s.ramp = Some(slope);
        let p = s.ramp_plan.as_mut().unwrap();
        p.shape = shape;
        s
    }

    #[test]
    fn a_long_ramp_gets_its_landings() {
        // 3 m at 6 % is 50 m: six flights of 8,33 m, five landings
        let s = ramp(RampShape::Landings, 0.06);
        let lay = s.layout(3.0);
        assert_eq!((lay.flights.len(), lay.landings.len()), (6, 5));
        assert!((lay.flights[0].run(0.0) - 50.0 / 6.0).abs() < 1e-9);
        let end = lay.flights[5].end(0.0);
        assert!(end.distance(DVec2::new(50.0 + 5.0 * 1.5, 0.0)) < 1e-9);
        assert!((lay.landings[4].1 - 2.5).abs() < 1e-9);
        assert!(s.ramp_problems(3.0).is_empty());
        assert!(!ramp(RampShape::Straight, 0.06)
            .ramp_problems(3.0)
            .is_empty());
        assert!(!ramp(RampShape::Landings, 0.1).ramp_problems(3.0).is_empty());
    }

    #[test]
    fn it_goes_back_and_forth_beside_itself() {
        let s = ramp(RampShape::Switchback, 1.0 / 12.0);
        let lay = s.layout(1.0);
        assert_eq!(lay.flights.len(), 2);
        assert!(lay.flights[1].start.distance(DVec2::new(6.0, 1.4)) < 1e-9);
        assert!(lay.flights[1].end(0.0).distance(DVec2::new(0.0, 1.4)) < 1e-9);
        // three lanes stand side by side
        let lay = s.layout(2.0);
        assert_eq!(lay.flights.len(), 3);
        assert!((lay.flights[2].start.y - 2.8).abs() < 1e-9);
        // the outer handrail goes round both landings, the inner across
        let outer = s.side_path(1.0, false, 0.05);
        assert_eq!(outer.len(), 6);
        assert!((outer[2].x - 7.45).abs() < 1e-9 && (outer[3].y - 1.95).abs() < 1e-9);
        assert_eq!(s.side_path(1.0, true, 0.05).len(), 4);
        assert_eq!(s.side_path(2.0, true, 0.05).len(), 8);
        for left in [true, false] {
            let p = s.side_path(2.0, left, 0.05);
            assert!(p.windows(2).all(|w| w[1].z >= w[0].z - 1e-9));
        }
    }

    #[test]
    fn it_comes_down_from_a_porch() {
        for shape in RampShape::ALL {
            let mut s = ramp(shape, 0.08);
            s.ramp_from_top(DVec2::new(5.0, 3.0), DVec2::Y, 0.45);
            let lay = s.layout(0.45);
            let f = lay.flights.last().unwrap();
            assert!(f.end(0.0).distance(DVec2::new(5.0, 3.0)) < 1e-9);
            assert!(f.dir.distance(DVec2::Y) < 1e-9);
        }
    }

    #[test]
    fn its_end_sets_its_slope() {
        let mut s = ramp(RampShape::Straight, 0.1);
        s.ramp_stretch(1.0, 10.0);
        assert!((s.ramp.unwrap() - 0.05).abs() < 1e-9);
        let mut s = ramp(RampShape::L, 0.1);
        s.ramp_stretch(1.0, 5.0);
        assert!((s.ramp.unwrap() - 0.05).abs() < 1e-9);
    }

    #[test]
    fn its_concrete_is_what_lies_between_its_faces() {
        // solid: the triangle under one flight
        let mut s = ramp(RampShape::Straight, 0.1);
        s.ramp_plan.as_mut().unwrap().solid = true;
        s.width = 2.0;
        let (l, a, v) = s.ramp_quantities(0.5);
        assert!((l - 5.0).abs() < 1e-9 && (a - 10.0).abs() < 1e-9);
        assert!((v - 2.5).abs() < 1e-9);
        // a finish takes its thickness off the concrete
        s.tread_finish = Some(crate::members::StepFinish {
            material: None,
            thickness: 0.05,
        });
        assert!((s.ramp_quantities(0.5).2 - 2.0 * 0.45 * 4.5 / 2.0).abs() < 1e-9);
        // the second flight's slab hangs from its landing's edge
        let s = ramp(RampShape::Landings, 0.1);
        let (p, f) = s.ramp_profiles(8.0, 0.8, 0.8);
        assert_eq!(p.len(), 4);
        assert!(f.len() < 3 || crate::polygon::signed_area2(&f).abs() < 1e-9);
    }
}
