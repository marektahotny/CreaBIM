//! Escalators and moving walkways (George 2026-12-22: "a este aj eskalator
//! (pohyblive automaticke schody)"): one element from its lower end up to
//! the storey it climbs to, with its truss, pit, steps or pallets,
//! balustrades and handrails. The floors open for it where it, or the room
//! over its steps, goes through them. A horizontal walkway is as long as it
//! is drawn.
//!
//! After Lapin BIM's Escalators.cs, used under the MIT License: Copyright
//! (c) 2026 Ciuntuc BIM Studio S.R.L. Its sizes are indicative, as there;
//! the maker's own are typed over them.

use crate::{ElementId, ElementKind, Model};
use glam::DVec2;
use serde::{Deserialize, Serialize};

fn off(b: &bool) -> bool {
    !*b
}

fn zero(v: &f64) -> bool {
    *v == 0.0
}

/// The going of a step (or a pallet), the length of a landing plate and of
/// the curve into the incline.
pub const GOING: f64 = 0.4;
pub const PLATE: f64 = 1.0;
pub const CURVE: f64 = 0.6;
/// How thick the band of steps is, and how high the decks beside it stand
/// over them.
pub const BAND: f64 = 0.12;
pub const DECK: f64 = 0.1;
/// The decks, skirts and balustrades on both sides of the steps together.
pub const SIDES: f64 = 0.6;

/// An escalator or a moving walkway.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Escalator {
    /// The storey its lower end stands on.
    pub level: ElementId,
    /// The one it climbs to; none: the level above, else its own rise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_level: Option<ElementId>,
    /// The middle of its lower end.
    pub at: DVec2,
    /// Degrees anticlockwise; at 0 it climbs to the right of the plan.
    #[serde(default, skip_serializing_if = "zero")]
    pub rotation: f64,
    /// Above its level.
    #[serde(default, skip_serializing_if = "zero")]
    pub base_offset: f64,
    /// Pallets with no steps.
    #[serde(default, skip_serializing_if = "off")]
    pub walkway: bool,
    /// Degrees; 0 for a horizontal walkway.
    pub inclination: f64,
    /// The steps' (the pallets') width.
    pub width: f64,
    /// Flat steps at each landing.
    pub flat: u32,
    /// m/s.
    pub speed: f64,
    /// It carries down.
    #[serde(default, skip_serializing_if = "off")]
    pub down: bool,
    /// Balustrades of sheet; else of glass.
    #[serde(default, skip_serializing_if = "off")]
    pub sheet: bool,
    /// The handrail's height over the steps.
    pub handrail: f64,
    /// The truss's depth under the steps.
    pub truss: f64,
    /// The pit's at the lower end.
    pub pit: f64,
    /// The height kept clear over the steps: the floors open for it.
    pub headroom: f64,
    /// Set by hand; none: up to the storey above.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rise: Option<f64>,
    /// A horizontal walkway's.
    pub length: f64,
}

/// A kind to start from.
#[derive(Clone, Copy, Debug)]
pub struct EscalatorKind {
    pub label: &'static str,
    pub walkway: bool,
    pub width: f64,
    pub inclination: f64,
    pub truss: f64,
}

const fn kind(
    label: &'static str,
    walkway: bool,
    width: f64,
    inclination: f64,
    truss: f64,
) -> EscalatorKind {
    EscalatorKind {
        label,
        walkway,
        width,
        inclination,
        truss,
    }
}

/// The kinds the tool offers.
pub const KINDS: [EscalatorKind; 6] = [
    kind("Escalator 1000 mm, 30°", false, 1.0, 30.0, 1.1),
    kind("Escalator 800 mm, 30°", false, 0.8, 30.0, 1.1),
    kind("Escalator 600 mm, 30°", false, 0.6, 30.0, 1.1),
    kind("Escalator 1000 mm, 35°", false, 1.0, 35.0, 1.1),
    kind("Horizontal moving walkway 1000 mm", true, 1.0, 0.0, 0.45),
    kind("Inclined moving walkway 1000 mm, 12°", true, 1.0, 12.0, 1.0),
];

/// One laid out along its length: x from its lower end, z over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EscalatorLayout {
    /// The lower end's floor, in the model.
    pub z0: f64,
    pub rise: f64,
    /// Where the incline starts, and its length in plan.
    pub start: f64,
    pub span: f64,
    pub length: f64,
    /// On the incline; none of a walkway.
    pub steps: usize,
    truss: f64,
    pit: f64,
}

impl EscalatorLayout {
    fn slope(&self) -> f64 {
        if self.span > 1e-9 {
            self.rise / self.span
        } else {
            0.0
        }
    }

    /// The line of the steps' noses.
    pub fn nose(&self, x: f64) -> f64 {
        ((x - self.start) * self.slope()).clamp(0.0, self.rise)
    }

    /// The truss's underside: in the pit, under the incline, under the
    /// upper landing.
    pub fn under(&self, x: f64) -> f64 {
        if self.slope() <= 0.0 {
            return -self.pit;
        }
        ((x - self.start) * self.slope() - self.truss)
            .max(-self.pit)
            .min((self.rise - self.truss).max(-self.pit))
    }

    /// Where the noses reach the height `z`; the whole length once it is
    /// over the upper end.
    pub fn reaches(&self, z: f64) -> f64 {
        if z >= self.rise - 1e-9 {
            return self.length;
        }
        self.start + z.max(0.0) / self.slope()
    }

    /// `x0`, the bends of the nose line between them, `x1`.
    pub fn bends(&self, x0: f64, x1: f64) -> Vec<f64> {
        let mid = [self.start, self.start + self.span];
        let mid = mid
            .into_iter()
            .filter(|x| self.span > 1e-9 && *x > x0 + 1e-9 && *x < x1 - 1e-9);
        std::iter::once(x0).chain(mid).chain([x1]).collect()
    }

    /// The points of the truss's underside, from the lower end.
    pub fn underside(&self) -> Vec<DVec2> {
        let mut xs = vec![0.0, self.length];
        if self.slope() > 0.0 {
            for z in [-self.pit, (self.rise - self.truss).max(-self.pit)] {
                xs.push(self.start + (z + self.truss) / self.slope());
            }
        }
        xs.retain(|x| *x >= 0.0 && *x <= self.length);
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        xs.into_iter()
            .map(|x| DVec2::new(x, self.under(x)))
            .collect()
    }

    /// Where its steps' noses (its pallets' joints) lie, comb to comb.
    pub fn noses(&self) -> Vec<f64> {
        let (x0, x1) = (PLATE, self.length - PLATE);
        let by = |from: f64, to: f64, g: f64| -> Vec<f64> {
            let n = ((to - from) / g + 1e-6).floor().max(0.0) as usize;
            (0..=n).map(|i| from + g * i as f64).collect()
        };
        if self.span < 1e-9 {
            return by(x0, x1, GOING);
        }
        let end = self.start + self.span;
        let n = if self.steps > 0 {
            self.steps
        } else {
            (self.span / GOING).round().max(1.0) as usize
        };
        let mut out = by(x0, self.start - CURVE / 2.0, GOING);
        out.extend((0..=n).map(|i| self.start + self.span * i as f64 / n as f64));
        out.extend(by(end + CURVE / 2.0, x1, GOING).into_iter().skip(1));
        out.push(x1);
        out
    }

    /// The span along it that a floor between the heights `z0..z1` must
    /// open: where the truss goes into it, or where it would leave less
    /// than `headroom` over the steps.
    pub fn opening(&self, z0: f64, z1: f64, headroom: f64) -> Option<(f64, f64)> {
        let n = (self.length / 0.05).ceil().max(40.0) as usize;
        let hit = |x: &f64| {
            self.z0 + self.under(*x) < z1 - 0.005 && self.z0 + self.nose(*x) + headroom > z0 + 0.005
        };
        let xs: Vec<f64> = (0..=n)
            .map(|i| self.length * i as f64 / n as f64)
            .filter(hit)
            .collect();
        let (a, b) = (*xs.first()?, *xs.last()?);
        (b - a > 0.05).then_some((a, b))
    }
}

impl Escalator {
    /// One of `k` with its lower end at `at`, climbing the way of
    /// `rotation`.
    pub fn new(level: ElementId, at: DVec2, rotation: f64, k: &EscalatorKind) -> Escalator {
        let mut e = Escalator {
            level,
            top_level: None,
            at,
            rotation,
            base_offset: 0.0,
            walkway: false,
            inclination: 30.0,
            width: 1.0,
            flat: 2,
            speed: 0.5,
            down: false,
            sheet: false,
            handrail: 0.9,
            truss: 1.1,
            pit: 1.1,
            headroom: 2.3,
            rise: None,
            length: 30.0,
        };
        e.become_kind(k);
        e
    }

    /// Takes the sizes of `k`; it keeps its place, its rise and its length.
    pub fn become_kind(&mut self, k: &EscalatorKind) {
        self.walkway = k.walkway;
        self.width = k.width;
        self.inclination = k.inclination;
        (self.truss, self.pit) = (k.truss, k.truss);
    }

    /// A walkway with no climb.
    pub fn is_flat(&self) -> bool {
        self.walkway && self.inclination < 0.5
    }

    pub fn outer_width(&self) -> f64 {
        self.width + SIDES
    }

    /// The most persons an hour it carries, by its width and speed, to the
    /// nearest hundred: Lapin's indicative values.
    pub fn capacity(&self) -> f64 {
        // of a step 600 mm wide; a third more for every 200 mm
        const NARROW: [(f64, f64); 3] = [(0.5, 3600.0), (0.65, 4400.0), (0.75, 4900.0)];
        let v = self.speed;
        let [a, b, c] = NARROW;
        let between = |p: (f64, f64), q: (f64, f64)| p.1 + (q.1 - p.1) * (v - p.0) / (q.0 - p.0);
        let narrow = if v <= a.0 {
            a.1 * v / a.0
        } else if v <= b.0 {
            between(a, b)
        } else if v <= c.0 {
            between(b, c)
        } else {
            c.1 * v / c.0
        };
        (narrow * (self.width / 0.6).max(0.5) / 100.0).round() * 100.0
    }

    /// Where the middle of a balustrade is, off the middle.
    pub fn side(&self) -> f64 {
        self.width / 2.0 + 0.12
    }

    /// The storey it climbs to, when its rise isn't typed.
    pub fn top(&self, model: &Model) -> Option<ElementId> {
        if self.is_flat() || self.rise.is_some() {
            return None;
        }
        self.top_level
            .filter(|t| model.level(*t).is_some())
            .or_else(|| crate::members::level_above(model, self.level))
    }

    pub fn rise_in(&self, model: &Model) -> f64 {
        if self.is_flat() {
            return 0.0;
        }
        let z = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
        let to = self
            .top(model)
            .map(|t| z(t) - z(self.level) - self.base_offset);
        self.rise
            .or(to)
            .or_else(|| model.level(self.level).map(|l| l.height))
            .filter(|r| *r > 0.05)
            .unwrap_or(3.0)
    }

    pub fn layout(&self, model: &Model) -> EscalatorLayout {
        let z0 = model.level(self.level).map_or(0.0, |l| l.elevation) + self.base_offset;
        let rise = self.rise_in(model);
        let ends = PLATE + f64::from(self.flat) * GOING + CURVE;
        let span = if self.is_flat() {
            0.0
        } else {
            rise / self.inclination.to_radians().tan()
        };
        let length = if self.is_flat() {
            self.length
        } else {
            2.0 * ends + span
        };
        EscalatorLayout {
            z0,
            rise,
            start: if self.is_flat() { length / 2.0 } else { ends },
            span,
            length,
            steps: if self.walkway {
                0
            } else {
                (span / GOING - 1e-6).ceil().max(1.0) as usize
            },
            truss: self.truss,
            pit: self.pit,
        }
    }

    /// A point `x` along it and `y` to its left, in the plan.
    pub fn to_plan(&self, x: f64, y: f64) -> DVec2 {
        self.at + DVec2::from_angle(self.rotation.to_radians()).rotate(DVec2::new(x, y))
    }

    /// Its whole width between two places along it.
    pub fn strip(&self, x0: f64, x1: f64) -> Vec<DVec2> {
        let w = self.outer_width() / 2.0;
        vec![
            self.to_plan(x0, -w),
            self.to_plan(x1, -w),
            self.to_plan(x1, w),
            self.to_plan(x0, w),
        ]
    }

    pub fn outline(&self, model: &Model) -> Vec<DVec2> {
        self.strip(0.0, self.layout(model).length)
    }

    /// The hole a floor of `outline` between the heights `z0..z1` gets for
    /// it: what of the opening lies in the floor, over its whole width.
    pub fn hole_in(
        &self,
        model: &Model,
        outline: &[DVec2],
        z0: f64,
        z1: f64,
    ) -> Option<Vec<DVec2>> {
        let (a, b) = self.layout(model).opening(z0, z1, self.headroom)?;
        let whole = self.strip(a, b);
        if whole.iter().all(|p| crate::polygon::contains(outline, *p)) {
            return Some(whole);
        }
        // the longest run of it inside the floor
        let w = self.outer_width() / 2.0;
        let n = ((b - a) / 0.05).ceil().max(1.0) as usize;
        let x = |i: usize| a + (b - a) * i as f64 / n as f64;
        let inside = |i: usize| {
            [-w, w]
                .iter()
                .all(|y| crate::polygon::contains(outline, self.to_plan(x(i), *y)))
        };
        let mut best: Option<(usize, usize)> = None;
        let mut from = None;
        for i in 0..=n + 1 {
            if i <= n && inside(i) {
                from.get_or_insert(i);
                continue;
            }
            if let Some(f) = from.take() {
                if best.is_none_or(|(p, q)| i - 1 - f > q - p) {
                    best = Some((f, i - 1));
                }
            }
        }
        best.filter(|(p, q)| q > p)
            .map(|(p, q)| self.strip(x(p), x(q)))
    }

    /// What does not work out, in words.
    pub fn problems(&self, model: &Model) -> Vec<&'static str> {
        let mut out = vec![];
        if !self.is_flat() && self.rise.is_none() && self.top(model).is_none() {
            out.push("There is no storey above: set its rise.");
        }
        let z = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
        if self
            .top(model)
            .is_some_and(|t| z(t) < z(self.level) + self.base_offset + 0.05)
        {
            out.push("The storey it climbs to is not above its lower end.");
        }
        if self.is_flat() && self.length < 2.0 * PLATE + GOING {
            out.push("The walkway is too short for its landings.");
        }
        out
    }

    pub fn validate(&self) -> Result<(), String> {
        let good = |v: f64| v.is_finite() && v > 0.0;
        if !(self.at.is_finite() && self.rotation.is_finite() && self.base_offset.is_finite()) {
            return Err("an escalator's place must be finite".into());
        }
        let sizes = [
            self.width,
            self.speed,
            self.handrail,
            self.truss,
            self.headroom,
            self.length,
        ];
        if !sizes.into_iter().all(good) || !self.pit.is_finite() || self.pit < 0.0 {
            return Err("an escalator's sizes must be above zero".into());
        }
        let least = if self.walkway { 0.0 } else { 5.0 };
        if !(least..=60.0).contains(&self.inclination) {
            return Err("an escalator's inclination must be 5 to 60°".into());
        }
        if self.rise.is_some_and(|r| !good(r)) {
            return Err("an escalator's rise must be above zero".into());
        }
        Ok(())
    }
}

/// The holes the escalators make in a floor of `outline` between `z0..z1`.
pub fn holes_in(model: &Model, outline: &[DVec2], z0: f64, z1: f64) -> Vec<Vec<DVec2>> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Escalator(x) => x.hole_in(model, outline, z0, z1),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Level, Transaction};

    fn house(n: usize) -> (Model, Vec<ElementId>) {
        let mut m = Model::new();
        let mut ids = vec![];
        for i in 0..n {
            let e = Element::new(
                format!("L{i}"),
                ElementKind::Level(Level {
                    elevation: 4.0 * i as f64,
                    height: 4.0,
                }),
            );
            ids.push(e.id);
            Transaction::new("l").insert(e).apply(&mut m).unwrap();
        }
        (m, ids)
    }

    #[test]
    fn its_length_follows_from_the_rise_and_the_inclination() {
        let (m, l) = house(2);
        let e = Escalator::new(l[0], DVec2::ZERO, 0.0, &KINDS[0]);
        let lay = e.layout(&m);
        assert_eq!(lay.rise, 4.0);
        let ends = 1.0 + 2.0 * 0.4 + 0.6;
        assert!((lay.length - (2.0 * ends + 4.0 * 3f64.sqrt())).abs() < 1e-9);
        assert_eq!((lay.nose(0.0), lay.nose(lay.length)), (0.0, 4.0));
        assert_eq!((lay.under(0.0), lay.under(lay.length)), (-1.1, 2.9));
        let n = lay.noses();
        assert!(n.windows(2).all(|w| w[1] > w[0]), "{n:?}");
        assert_eq!((n[0], *n.last().unwrap()), (1.0, lay.length - 1.0));
    }

    #[test]
    fn it_carries_more_the_wider_and_the_faster_it_is() {
        let at = |k: usize, v: f64| {
            let mut e = Escalator::new(ElementId::new(), DVec2::ZERO, 0.0, &KINDS[k]);
            e.speed = v;
            e.capacity()
        };
        assert_eq!(
            (at(2, 0.5), at(1, 0.5), at(0, 0.5)),
            (3600.0, 4800.0, 6000.0)
        );
        assert_eq!((at(2, 0.65), at(0, 0.75)), (4400.0, 8200.0));
    }

    #[test]
    fn a_flat_walkway_is_as_long_as_drawn() {
        let (m, l) = house(2);
        let mut e = Escalator::new(l[0], DVec2::ZERO, 0.0, &KINDS[4]);
        e.length = 12.0;
        let lay = e.layout(&m);
        assert_eq!((lay.length, lay.rise, lay.under(5.0)), (12.0, 0.0, -0.45));
        assert_eq!(e.top(&m), None);
        assert!(e.problems(&m).is_empty());
        e.length = 2.0;
        assert_eq!(e.problems(&m).len(), 1);
    }

    #[test]
    fn floors_open_for_the_pit_and_for_the_headroom() {
        let (m, l) = house(2);
        let e = Escalator::new(l[0], DVec2::new(5.0, 5.0), 0.0, &KINDS[0]);
        let lay = e.layout(&m);
        // the lower floor: from its end to where the truss comes out of it
        let (a, b) = lay.opening(-0.2, 0.0, e.headroom).unwrap();
        assert!(a == 0.0 && lay.under(b) < 0.0 && lay.under(b + 0.1) > -0.05);
        // the upper one: from where 2.3 m are left under it to its end
        let (a, b) = lay.opening(3.8, 4.0, e.headroom).unwrap();
        assert!((lay.nose(a) - 1.5).abs() < 0.05 && (b - lay.length).abs() < 1e-9);
        // a floor two storeys up is left whole
        assert_eq!(lay.opening(7.8, 8.0, e.headroom), None);
        let floor = crate::polygon::rectangle(DVec2::ZERO, DVec2::new(40.0, 10.0));
        let h = e.hole_in(&m, &floor, 3.8, 4.0).unwrap();
        let area = crate::polygon::signed_area2(&h).abs() / 2.0;
        assert!((area - (b - a) * 1.6).abs() < 1e-6);
        // a floor that ends over it opens up to its edge
        let short = crate::polygon::rectangle(DVec2::ZERO, DVec2::new(14.0, 10.0));
        let h = e.hole_in(&m, &short, 3.8, 4.0).unwrap();
        let x = h.iter().fold(0.0, |a: f64, p| a.max(p.x));
        assert!(x < 14.0 && x > 13.9);
    }

    #[test]
    fn every_kind_is_sound() {
        let (m, l) = house(3);
        for k in &KINDS {
            let mut e = Escalator::new(l[0], DVec2::ZERO, 90.0, k);
            e.validate().unwrap();
            assert!(e.problems(&m).is_empty(), "{}", k.label);
            e.top_level = Some(l[2]);
            assert_eq!(e.rise_in(&m), if e.is_flat() { 0.0 } else { 8.0 });
            e.rise = Some(2.5);
            assert_eq!(e.rise_in(&m), if e.is_flat() { 0.0 } else { 2.5 });
        }
    }
}
