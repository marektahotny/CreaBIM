//! An escalator's or a moving walkway's bodies and its plan: the truss,
//! the decks, the steps or pallets, the landing plates, the balustrades and
//! handrails. After Lapin BIM's Escalators.cs (MIT License, Copyright (c)
//! 2026 Ciuntuc BIM Studio S.R.L.).

use crate::plan::{Pen, PlanItem};
use crate::TriMesh;
use creabim_core::escalator::{Escalator, EscalatorLayout, BAND, CURVE, DECK, PLATE};
use creabim_core::{polygon, Element, Model};
use glam::{DVec2, DVec3};

/// What a part of one is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscalatorPart {
    /// The truss's cladding, the decks and landing plates.
    Truss,
    Steps,
    Glass,
    /// A balustrade of sheet.
    Sheet,
    Handrail,
}

impl EscalatorPart {
    pub fn color(self) -> [f32; 3] {
        match self {
            EscalatorPart::Truss => [0.67, 0.69, 0.71],
            EscalatorPart::Steps => [0.37, 0.39, 0.42],
            EscalatorPart::Glass => crate::scene::GLASS_COLOR,
            EscalatorPart::Sheet => [0.78, 0.79, 0.80],
            EscalatorPart::Handrail => [0.12, 0.13, 0.14],
        }
    }
}

/// The cladding of the truss, which is open inside.
const SHEET: f64 = 0.03;
/// Half the handrail's width, its underside and top about its height.
const RAIL: f64 = 0.04;

struct Build<'a> {
    own: &'a Escalator,
    lay: EscalatorLayout,
    out: Vec<(EscalatorPart, TriMesh)>,
}

impl Build<'_> {
    /// A profile along it (x, height over its lower end) swept across.
    fn sweep(&mut self, part: EscalatorPart, profile: &[DVec2], (y0, y1): (f64, f64)) {
        let i = match self.out.iter().position(|(p, _)| *p == part) {
            Some(i) => i,
            None => {
                self.out.push((part, TriMesh::default()));
                self.out.len() - 1
            }
        };
        let mesh = &mut self.out[i].1;
        let at = |p: DVec2, y: f64| self.own.to_plan(p.x, y).extend(self.lay.z0 + p.y);
        let way = |v: DVec3| {
            let o = self.own.to_plan(0.0, 0.0);
            (self.own.to_plan(v.x, v.y) - o).extend(v.z)
        };
        let ccw = polygon::signed_area2(profile) > 0.0;
        let n = profile.len();
        for (i, a) in profile.iter().enumerate() {
            let b = profile[(i + 1) % n];
            let d = b - *a;
            if d.length() < 1e-9 {
                continue;
            }
            let out = if ccw { -d.perp() } else { d.perp() }.normalize();
            mesh.add_quad(
                [at(*a, y0), at(b, y0), at(b, y1), at(*a, y1)],
                way(DVec3::new(out.x, 0.0, out.y)),
            );
        }
        let tris = polygon::triangulate(profile);
        for (y, s) in [(y0, -1.0), (y1, 1.0)] {
            let pts: Vec<DVec3> = profile.iter().map(|p| at(*p, y)).collect();
            mesh.add_polygon(&pts, &tris, way(DVec3::Y * s));
        }
    }

    /// A band along the noses from `lo` to `hi` over them.
    fn band(&self, x0: f64, x1: f64, lo: f64, hi: f64) -> Vec<DVec2> {
        let xs = self.lay.bends(x0, x1);
        let at = |x: &f64, by: f64| DVec2::new(*x, self.lay.nose(*x) + by);
        let mut out: Vec<DVec2> = xs.iter().map(|x| at(x, lo)).collect();
        out.extend(xs.iter().rev().map(|x| at(x, hi)));
        out
    }

    /// The steps with their risers, or the pallets' band.
    fn steps(&self) -> Vec<DVec2> {
        let l = &self.lay;
        let (x0, x1) = (PLATE, l.length - PLATE);
        if l.steps == 0 {
            return self.band(x0, x1, -BAND, 0.0);
        }
        let n = l.steps as f64;
        let (g, r) = (l.span / n, l.rise / n);
        let mut out: Vec<DVec2> = l
            .bends(x0, x1)
            .iter()
            .map(|x| DVec2::new(*x, l.nose(*x) - BAND))
            .collect();
        out.push(DVec2::new(x1, l.rise));
        for i in (0..l.steps).rev() {
            let (x, z) = (l.start + i as f64 * g, (i + 1) as f64 * r);
            if i + 1 < l.steps {
                out.push(DVec2::new(x + g, z));
            }
            out.push(DVec2::new(x, z));
        }
        out.push(DVec2::new(l.start, 0.0));
        out.push(DVec2::new(x0, 0.0));
        out
    }
}

/// The bodies of one, in the model.
pub fn parts(model: &Model, own: &Escalator) -> Vec<(EscalatorPart, TriMesh)> {
    let lay = own.layout(model);
    let mut b = Build {
        own,
        lay,
        out: vec![],
    };
    use EscalatorPart::*;
    let l = lay.length;
    let (w, s) = (own.outer_width() / 2.0, own.width / 2.0);

    // the truss's sides, its bottom and its ends; under a shallow truss
    // there may be nothing
    let top: Vec<DVec2> = lay
        .bends(0.0, l)
        .into_iter()
        .map(|x| DVec2::new(x, lay.nose(x) - BAND))
        .collect();
    let under = lay.underside();
    let deep = |x: f64| lay.nose(x) - BAND - lay.under(x);
    let least = under
        .iter()
        .chain(&top)
        .map(|p| deep(p.x))
        .fold(f64::INFINITY, f64::min);
    if least > 2.0 * SHEET {
        let mut side = under.clone();
        side.extend(top.iter().rev());
        b.sweep(Truss, &side, (-w, -w + SHEET));
        b.sweep(Truss, &side, (w - SHEET, w));
        let mut bottom = under.clone();
        bottom.extend(under.iter().rev().map(|p| *p + DVec2::Y * SHEET));
        b.sweep(Truss, &bottom, (-w + SHEET, w - SHEET));
        for (x0, x1) in [(0.0, SHEET), (l - SHEET, l)] {
            let (lo, hi) = (
                lay.under(x0).max(lay.under(x1)) + SHEET,
                lay.nose(x0) - BAND,
            );
            let end = [
                DVec2::new(x0, lo),
                DVec2::new(x1, lo),
                DVec2::new(x1, hi),
                DVec2::new(x0, hi),
            ];
            b.sweep(Truss, &end, (-w + SHEET, w - SHEET));
        }
    }
    let deck = b.band(PLATE, l - PLATE, -BAND, DECK);
    b.sweep(Truss, &deck, (-w, -s - 0.005));
    b.sweep(Truss, &deck, (s + 0.005, w));
    for (x0, x1) in [(0.0, PLATE), (l - PLATE, l)] {
        let plate = b.band(x0, x1, -BAND, 0.0);
        b.sweep(Truss, &plate, (-w, w));
    }
    let steps = b.steps();
    b.sweep(Steps, &steps, (-s, s));

    let (x0, x1) = (PLATE - 0.35, l - PLATE + 0.35);
    let y = own.side();
    let (part, t) = if own.sheet {
        (Sheet, 0.025)
    } else {
        (Glass, 0.01)
    };
    let h = own.handrail;
    // on the plates it stands on them, over the decks between
    let panel = b.band(x0, x1, 0.0, h - 0.05);
    let rail = b.band(x0 - RAIL, x1 + RAIL, h - 0.05, h);
    for m in [-y, y] {
        b.sweep(part, &panel, (m - t, m + t));
        b.sweep(Handrail, &rail, (m - RAIL, m + RAIL));
    }
    b.out
}

/// The whole of it as one body.
pub fn mesh(model: &Model, own: &Escalator) -> TriMesh {
    let mut m = TriMesh::default();
    for (_, p) in parts(model, own) {
        m.append(&p);
    }
    m
}

/// The plan of one cut at height `cut` of a storey whose floor is at
/// `floor`: seen up to the cut from where the floor opens for it, over the
/// cut a thin dash and two dots, the arrow the way it carries.
pub fn plan_items(
    model: &Model,
    e: &Element,
    own: &Escalator,
    cut: f64,
    floor: f64,
) -> Vec<PlanItem> {
    let mut items = vec![];
    let lay = own.layout(model);
    let l = lay.length;
    let top = lay.z0 + lay.rise;
    if lay.z0 >= cut || top < floor - 0.05 {
        return items;
    }
    let from = if lay.z0 >= floor - 0.05 {
        0.0
    } else {
        // seen through the floor's opening
        match lay.opening(floor - 0.25, floor, own.headroom) {
            Some((a, _)) => a,
            None => return items,
        }
    };
    let to = lay.reaches(cut - lay.z0);
    let line = |items: &mut Vec<PlanItem>, pen: Pen, a: (f64, f64), b: (f64, f64)| {
        items.push(PlanItem::Line {
            id: e.id,
            pen,
            a: own.to_plan(a.0, a.1),
            b: own.to_plan(b.0, b.1),
        });
    };
    let (w, s, y) = (own.outer_width() / 2.0, own.width / 2.0, own.side());
    // its long lines between two places, and its ends there
    let along = |items: &mut Vec<PlanItem>, pen: Pen, x0: f64, x1: f64| {
        for v in [w, s] {
            for v in [-v, v] {
                line(items, pen, (x0, v), (x1, v));
            }
        }
        let (a, b) = (x0.max(PLATE - 0.35 - RAIL), x1.min(l - PLATE + 0.35 + RAIL));
        if b - a > 1e-6 {
            for v in [-y - RAIL, -y + RAIL, y - RAIL, y + RAIL] {
                line(items, pen, (a, v), (b, v));
            }
            for (x, end) in [(a, a > x0 + 1e-6), (b, b < x1 - 1e-6)] {
                if end {
                    for m in [-y, y] {
                        line(items, pen, (x, m - RAIL), (x, m + RAIL));
                    }
                }
            }
        }
    };
    along(&mut items, Pen::Symbol, from, to);
    line(&mut items, Pen::Symbol, (from, -w), (from, w));
    for x in lay.noses() {
        if x > from + 1e-6 && x < to - 1e-6 {
            line(&mut items, Pen::Symbol, (x, -s), (x, s));
        }
    }
    if to < l - 1e-6 {
        along(&mut items, Pen::Overhead, to, l);
        line(&mut items, Pen::Overhead, (l, -w), (l, w));
        // the break where the plan cuts it
        let zig = [
            (to - 0.2, -w),
            (to - 0.04, -0.08),
            (to - 0.12, 0.02),
            (to + 0.12, -0.02),
            (to + 0.04, 0.08),
            (to + 0.2, w),
        ];
        for p in zig.windows(2) {
            line(&mut items, Pen::Symbol, p[0], p[1]);
        }
    } else {
        line(&mut items, Pen::Symbol, (l, -w), (l, w));
    }
    let (a, b) = (
        (from + 0.2).max(PLATE + 0.2),
        (to - 0.35).min(l - PLATE - 0.2),
    );
    if b - a > CURVE {
        let (tail, head, d) = if own.down { (b, a, -1.0) } else { (a, b, 1.0) };
        line(&mut items, Pen::Symbol, (tail, 0.0), (head, 0.0));
        for v in [-0.12, 0.12] {
            line(&mut items, Pen::Symbol, (head - d * 0.25, v), (head, 0.0));
        }
        items.push(PlanItem::Polygon {
            id: e.id,
            pen: Pen::Symbol,
            points: (0..12)
                .map(|i| {
                    let p = DVec2::from_angle(f64::from(i) * std::f64::consts::TAU / 12.0) * 0.05;
                    own.to_plan(tail + p.x, p.y)
                })
                .collect(),
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::escalator::KINDS;
    use creabim_core::{ElementId, ElementKind, Level, Transaction};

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
    fn every_kind_has_a_body_from_its_pit_to_its_handrail() {
        let (m, l) = house(2);
        for k in &KINDS {
            let mut x = Escalator::new(l[0], DVec2::new(3.0, 2.0), 30.0, k);
            x.sheet = k.width < 1.0;
            let lay = x.layout(&m);
            let b = mesh(&m, &x).bounds().unwrap();
            assert!((f64::from(b.0.z) + x.pit).abs() < 1e-3, "{}", k.label);
            let top = lay.rise + x.handrail;
            assert!((f64::from(b.1.z) - top).abs() < 1e-3, "{}", k.label);
            assert_eq!(parts(&m, &x).len(), 4, "{}", k.label);
            for (p, m) in parts(&m, &x) {
                // every body closed, its faces turned out
                let v: f64 = m
                    .indices
                    .chunks_exact(3)
                    .map(|t| {
                        let p = |i: usize| glam::Vec3::from(m.positions[t[i] as usize]).as_dvec3();
                        let (a, b, c) = (p(0), p(1), p(2));
                        let n = glam::Vec3::from(m.normals[t[0] as usize]).as_dvec3();
                        let f = (b - a).cross(c - a);
                        a.dot(b.cross(c)) / 6.0 * f.dot(n).signum()
                    })
                    .sum();
                assert!(v > 0.0, "{} {p:?} {v}", k.label);
            }
        }
    }

    #[test]
    fn the_plans_show_it_up_to_the_cut_and_through_the_floor_above() {
        let (m, l) = house(3);
        let x = Escalator::new(l[0], DVec2::ZERO, 0.0, &KINDS[0]);
        let e = Element::new("E", ElementKind::Escalator(x.clone()));
        let pens = |cut: f64, floor: f64| {
            let items = plan_items(&m, &e, &x, cut, floor);
            let n = |p: Pen| {
                items
                    .iter()
                    .filter(|i| matches!(i, PlanItem::Line { pen, .. } if *pen == p))
                    .count()
            };
            (n(Pen::Symbol), n(Pen::Overhead))
        };
        let (seen, over) = pens(1.1, 0.0);
        assert!(seen > 10 && over > 4);
        let (seen, over) = pens(5.1, 4.0);
        assert!(seen > 10 && over == 0);
        assert_eq!(pens(9.1, 8.0), (0, 0));
    }
}
