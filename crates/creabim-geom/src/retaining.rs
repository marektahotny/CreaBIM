//! A retaining wall's body and its plan: the stem cut, or its crown seen
//! from above, and the footing under the ground, thin dashed.

use crate::plan::{Pen, PlanItem};
use crate::TriMesh;
use creabim_core::retaining::RetainingWall;
use creabim_core::{polygon, Element, Model};
use glam::{DVec2, DVec3};

/// Concrete with no material set.
pub const COLOR: [f32; 3] = [0.66, 0.66, 0.64];

/// The whole of it, the footing with the stem.
pub fn mesh(model: &Model, w: &RetainingWall) -> TriMesh {
    let mut out = TriMesh::default();
    for f in w.body(model) {
        // the face's own normal, whatever its shape
        let n = (0..f.len())
            .map(|i| (f[i] - f[0]).cross(f[(i + 1) % f.len()] - f[0]))
            .sum::<DVec3>()
            .normalize_or_zero();
        if n == DVec3::ZERO {
            continue;
        }
        if let [a, b, c, d] = f[..] {
            out.add_quad([a, b, c, d], n);
            continue;
        }
        // an end: upright, laid flat to be split into triangles
        let along = DVec3::Z.cross(n).normalize_or(DVec3::X);
        let up = n.cross(along);
        let flat: Vec<DVec2> = f
            .iter()
            .map(|p| DVec2::new((*p - f[0]).dot(along), (*p - f[0]).dot(up)))
            .collect();
        out.add_polygon(&f, &polygon::triangulate(&flat), n);
    }
    out
}

/// Is it cut by a plane at height `z`?
pub fn cut_at(model: &Model, w: &RetainingWall, z: f64) -> bool {
    let (lo, hi) = w.span(model);
    lo < z && z < hi
}

/// The wall in a site plan: its crown from above and the foot of its
/// leaning front, the footing under the ground left out as the
/// building's foundations are.
pub fn site_items(model: &Model, e: &Element, w: &RetainingWall) -> Vec<PlanItem> {
    plan_items(model, e, w, f64::INFINITY)
        .into_iter()
        .filter(|it| {
            matches!(
                it,
                PlanItem::Line {
                    pen: Pen::Projection,
                    ..
                } | PlanItem::Polygon {
                    pen: Pen::Projection,
                    ..
                }
            )
        })
        .collect()
}

/// The plan of one cut at height `z`.
pub fn plan_items(model: &Model, e: &Element, w: &RetainingWall, z: f64) -> Vec<PlanItem> {
    let mut items = vec![];
    // what is cut, a closed wall with its inside left open
    let cut = |items: &mut Vec<PlanItem>, rings: Vec<Vec<DVec2>>| {
        if let (true, [a, b]) = (w.closed, &rings[..]) {
            let inside = |a: &[DVec2], b: &[DVec2]| b.iter().all(|p| polygon::contains(a, *p));
            let pair = match (inside(a, b), inside(b, a)) {
                (true, _) => Some((a, b)),
                (_, true) => Some((b, a)),
                _ => None,
            };
            if let Some((outer, hole)) = pair {
                items.push(PlanItem::Fill {
                    id: e.id,
                    points: polygon::bridged(outer, std::slice::from_ref(hole)),
                    hatch: crate::plan::hatch_of(model, e.id),
                    rgb: creabim_core::material_of(model, e).map(|(_, m)| m.color),
                });
                outline(items, e, Pen::Cut, outer);
                outline(items, e, Pen::Cut, hole);
                return;
            }
        }
        items.extend(rings.into_iter().map(|points| PlanItem::Polygon {
            id: e.id,
            pen: Pen::Cut,
            points,
        }));
    };
    // the footing: under the ground, or cut on a foundation plan
    let foot = w.stem(model, |s| {
        (z > s.bottom && z <= s.footing).then(|| w.edges(s))
    });
    cut(&mut items, foot);
    let under = w.stem(model, |s| (z > s.footing).then(|| w.edges(s)));
    for r in under {
        outline(&mut items, e, Pen::Hidden, &r);
    }
    cut(&mut items, w.stem_at(model, z));
    // its crown seen from above, and the foot of a leaning front at the
    // low ground
    for r in w.stem(model, |s| (s.crown <= z).then(|| w.faces(0.0))) {
        outline(&mut items, e, Pen::Projection, &r);
    }
    if w.front_batter > 0.0 {
        for run in w.runs(model) {
            let foot = |s: &creabim_core::retaining::Station| {
                let low = s.ground.max(s.footing);
                (low < z && s.crown > low).then(|| s.point(w.faces(s.crown - low).0))
            };
            for p in run.windows(2) {
                if let (Some(a), Some(b)) = (foot(&p[0]), foot(&p[1])) {
                    items.push(PlanItem::Line {
                        id: e.id,
                        pen: Pen::Projection,
                        a,
                        b,
                    });
                }
            }
        }
    }
    items
}

fn outline(items: &mut Vec<PlanItem>, e: &Element, pen: Pen, ring: &[DVec2]) {
    for (i, a) in ring.iter().enumerate() {
        items.push(PlanItem::Line {
            id: e.id,
            pen,
            a: *a,
            b: ring[(i + 1) % ring.len()],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::drawpath::{rectangle, DrawnPath};
    use creabim_core::{ElementKind, Level, Transaction};

    fn wall(path: DrawnPath) -> (Model, RetainingWall) {
        let mut m = Model::new();
        let e = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let w = RetainingWall::new(e.id, path);
        Transaction::new("l").insert(e).apply(&mut m).unwrap();
        (m, w)
    }

    #[test]
    fn its_mesh_is_closed_and_holds_its_concrete() {
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let bent = DrawnPath::open(vec![p(0.0, 0.0), p(5.0, 0.0), p(5.0, 5.0)], vec![0.0, 0.4]);
        for path in [bent, rectangle(p(0.0, 0.0), p(6.0, 4.0)).unwrap()] {
            for left in [true, false] {
                let (m, mut w) = wall(path.clone());
                w.high_left = left;
                w.toe = 0.2;
                w.front_batter = 10.0;
                (w.key_width, w.key_depth) = (0.3, 0.2);
                let mesh = mesh(&m, &w);
                assert!(mesh.is_closed());
                let v = w.quantities(&m).volume;
                assert!((mesh.volume() - v).abs() < 1e-3, "{} {v}", mesh.volume());
            }
        }
    }

    #[test]
    fn the_site_plan_shows_its_stem_without_the_footing() {
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let (mut m, w) = wall(DrawnPath::piece(p(0.0, 0.0), p(8.0, 0.0), 0.0));
        let e = Element::new("W", ElementKind::RetainingWall(w.clone()));
        let id = e.id;
        Transaction::new("w").insert(e).apply(&mut m).unwrap();
        let mut v = creabim_core::View::plan(w.level);
        v.graphics.range.from_above = true;
        v.graphics.range.footprint = true;
        let view = Element::new("Site", ElementKind::View(v));
        let site = view.id;
        Transaction::new("v").insert(view).apply(&mut m).unwrap();
        let ends: Vec<DVec2> = crate::section::view_drawing(&m, site)
            .unwrap()
            .items
            .iter()
            .filter(|i| i.id() == id)
            .flat_map(|i| match i {
                PlanItem::Line { a, b, .. } => vec![*a, *b],
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(ends.len(), 8);
        let (y0, y1) = ends
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
        assert!((y1 - y0 - w.thickness).abs() < 1e-9, "{y0} {y1}");
    }

    #[test]
    fn the_plan_cuts_its_stem_or_shows_its_crown() {
        let p = |x: f64, y: f64| DVec2::new(x, y);
        let count = |w: &RetainingWall, m: &Model, z: f64| {
            let e = Element::new("W", ElementKind::RetainingWall(w.clone()));
            let items = plan_items(m, &e, w, z);
            let lines = |p: Pen| {
                items
                    .iter()
                    .filter(|i| matches!(i, PlanItem::Line { pen, .. } if *pen == p))
                    .count()
            };
            let cuts = items
                .iter()
                .filter(|i| matches!(i, PlanItem::Polygon { pen: Pen::Cut, .. }))
                .count();
            (cuts, lines(Pen::Projection), lines(Pen::Hidden))
        };
        let (m, mut w) = wall(DrawnPath::piece(p(0.0, 0.0), p(8.0, 0.0), 0.0));
        assert_eq!(count(&w, &m, 1.1), (0, 4, 4));
        w.height = 2.0;
        assert_eq!(count(&w, &m, 1.1), (1, 0, 4));
        // its crown falls through the cut half-way
        w.height_end = Some(0.2);
        assert_eq!(count(&w, &m, 1.1), (1, 4, 4));
        // on a foundation plan its footing is cut
        assert_eq!(count(&w, &m, -0.4), (1, 0, 0));
    }
}
