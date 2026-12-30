//! The ground a building without walls covers: a shelter or a hall on
//! columns (George 2026-12-23). STN 73 4055 bounds the built-up area of
//! an open or half-open building by the envelope drawn along the outer
//! faces of its upright members, and the roof's overhang past them does
//! not count (decree 300/2009 Z. z., § 9a (2)).

use creabim_core::objects::hull;
use creabim_core::polygon::{contains, signed_area2};
use creabim_core::{levels, room, ElementId, ElementKind, Model};
use glam::DVec2;

/// How high over a storey's floor its columns are cut, m.
const CUT: f64 = 1.0;

/// The covered ground, part by part: columns standing under one roof (or
/// under roofs that touch) are one part, those under no roof another.
#[derive(Clone, Debug)]
pub struct OpenPrint {
    parts: Vec<Part>,
    /// The storey its columns are cut on.
    pub level: ElementId,
    /// The highest of the columns' tops over the project's zero, m.
    pub crown: f64,
}

#[derive(Clone, Debug)]
struct Part {
    /// The envelope of the columns' outer faces.
    hull: Vec<DVec2>,
    /// The roofs over them, grown to reach the outermost column face: an
    /// L-shaped roof keeps its inner corner out. None: the whole hull.
    roofs: Vec<Vec<DVec2>>,
}

/// The area of what `inside` picks out of `polys`, given which of them a
/// point lies in: exact for straight edges. Between two neighbouring
/// heights at which an edge ends or two edges cross, the width of the
/// picked part changes evenly, so its middle width does for the band.
pub(crate) fn area_where(polys: &[&[DVec2]], inside: impl Fn(&[bool]) -> bool) -> f64 {
    let edges: Vec<(usize, DVec2, DVec2)> = polys
        .iter()
        .enumerate()
        .flat_map(|(k, p)| (0..p.len()).map(move |i| (k, p[i], p[(i + 1) % p.len()])))
        .collect();
    let mut ys: Vec<f64> = edges.iter().map(|e| e.1.y).collect();
    for (i, (_, a, b)) in edges.iter().enumerate() {
        for (_, c, d) in &edges[i + 1..] {
            let (r, s) = (*b - *a, *d - *c);
            let den = r.perp_dot(s);
            if den.abs() < 1e-12 {
                continue;
            }
            let t = (*c - *a).perp_dot(s) / den;
            let u = (*c - *a).perp_dot(r) / den;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                ys.push(a.y + r.y * t);
            }
        }
    }
    ys.sort_by(f64::total_cmp);
    let mut sum = 0.0;
    for w in ys.windows(2) {
        let (y, h) = ((w[0] + w[1]) / 2.0, w[1] - w[0]);
        if h < 1e-9 {
            continue;
        }
        let mut xs: Vec<(f64, usize)> = edges
            .iter()
            .filter(|(_, a, b)| (a.y > y) != (b.y > y))
            .map(|(k, a, b)| (a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y), *k))
            .collect();
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut flags = vec![false; polys.len()];
        for i in 0..xs.len() {
            flags[xs[i].1] ^= true;
            if i + 1 < xs.len() && inside(&flags) {
                sum += (xs[i + 1].0 - xs[i].0) * h;
            }
        }
    }
    sum
}

/// How far `p` lies outside `poly`; 0 inside it.
fn outside_by(poly: &[DVec2], p: DVec2) -> f64 {
    if contains(poly, p) {
        return 0.0;
    }
    (0..poly.len())
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let d = b - a;
            let t = ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            p.distance(a + d * t)
        })
        .fold(f64::MAX, f64::min)
}

/// Do two roofs meet in plan, within `eps`?
fn touch(a: &[DVec2], b: &[DVec2], eps: f64) -> bool {
    a.iter().any(|p| outside_by(b, *p) <= eps)
        || b.iter().any(|p| outside_by(a, *p) <= eps)
        || area_where(&[a, b], |f| f[0] && f[1]) > 1e-6
}

/// What the columns of the first storey above ground cover. None where
/// no column stands there.
pub fn of_columns(model: &Model) -> Option<OpenPrint> {
    let columns: Vec<(f64, f64, Vec<DVec2>)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Column(c) => {
                let (z0, z1) = c.span(model);
                Some((z0, z1, c.outline()))
            }
            _ => None,
        })
        .collect();
    // whatever level they were drawn on: posts set on the footings rise
    // through the ground floor too
    let (level, crown, standing) = levels::sorted(model)
        .into_iter()
        .filter(|(id, ..)| room::storey_number(model, *id) >= 1)
        .map(|(id, _, l)| {
            let z = l.elevation + CUT;
            let here = || columns.iter().filter(move |(z0, z1, _)| *z0 < z && *z1 > z);
            let crown = here().map(|c| c.1).fold(f64::MIN, f64::max);
            (id, crown, here().map(|c| c.2.clone()).collect::<Vec<_>>())
        })
        .find(|c| !c.2.is_empty())?;

    // roofs that meet are one roof
    let mut roofs: Vec<Vec<Vec<DVec2>>> = vec![];
    for e in model.iter() {
        let ElementKind::Roof(r) = &e.kind else {
            continue;
        };
        let one = r.eave_outline();
        if one.len() < 3 {
            continue;
        }
        let (meets, mut apart): (Vec<_>, Vec<_>) = roofs
            .into_iter()
            .partition(|g| g.iter().any(|o| touch(o, &one, 0.1)));
        let mut group: Vec<Vec<DVec2>> = meets.into_iter().flatten().collect();
        group.push(one);
        apart.push(group);
        roofs = apart;
    }

    // each column under the roof nearest its middle, half a metre off at most
    let mut under: Vec<Vec<DVec2>> = vec![vec![]; roofs.len()];
    let mut loose: Vec<DVec2> = vec![];
    for c in standing {
        let mid = c.iter().sum::<DVec2>() / c.len().max(1) as f64;
        let best = roofs
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let d = g
                    .iter()
                    .map(|r| outside_by(r, mid))
                    .fold(f64::MAX, f64::min);
                (i, d)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((i, d)) if d <= 0.5 => under[i].extend(c),
            _ => loose.extend(c),
        }
    }
    let mut parts = vec![];
    for (group, points) in roofs.into_iter().zip(under) {
        if points.is_empty() {
            continue;
        }
        let out = points
            .iter()
            .map(|p| {
                group
                    .iter()
                    .map(|r| outside_by(r, *p))
                    .fold(f64::MAX, f64::min)
            })
            .fold(0.0, f64::max);
        // a hair more under several, so roofs side by side leave no gap
        let grow = if group.len() > 1 { out.max(0.05) } else { out };
        let roofs = group
            .iter()
            .map(|r| {
                let mut r = r.clone();
                if signed_area2(&r) < 0.0 {
                    r.reverse();
                }
                creabim_core::members::offset_polygon(&r, grow)
            })
            .collect();
        parts.push(Part {
            hull: hull(&points),
            roofs,
        });
    }
    if !loose.is_empty() {
        parts.push(Part {
            hull: hull(&loose),
            roofs: vec![],
        });
    }
    Some(OpenPrint {
        parts,
        level,
        crown,
    })
}

impl OpenPrint {
    /// The covered area, m².
    pub fn area(&self) -> f64 {
        self.measure(&[])
    }

    /// How much of the area `boundary` less its `holes` lies on it, m².
    pub fn shared_with(&self, boundary: &[DVec2], holes: &[Vec<DVec2>]) -> f64 {
        let mut with: Vec<&[DVec2]> = vec![boundary];
        with.extend(holes.iter().map(|h| h.as_slice()));
        self.measure(&with)
    }

    /// The covered area lying in the first of `with` and in none of the
    /// rest; all of it where `with` is empty.
    fn measure(&self, with: &[&[DVec2]]) -> f64 {
        let mut polys: Vec<&[DVec2]> = with.to_vec();
        let mut spans = vec![];
        for p in &self.parts {
            let hull = polys.len();
            polys.push(&p.hull);
            polys.extend(p.roofs.iter().map(|r| r.as_slice()));
            spans.push((hull, polys.len()));
        }
        area_where(&polys, |f| {
            (with.is_empty() || (f[0] && !f[1..with.len()].iter().any(|x| *x)))
                && spans.iter().any(|&(hull, end)| {
                    f[hull] && (end == hull + 1 || f[hull + 1..end].iter().any(|x| *x))
                })
        })
    }

    /// Does `p` lie on it?
    pub fn covers(&self, p: DVec2) -> bool {
        self.parts.iter().any(|q| {
            contains(&q.hull, p) && (q.roofs.is_empty() || q.roofs.iter().any(|r| contains(r, p)))
        })
    }

    /// Its size along the plan's axes, m.
    pub fn extent(&self) -> Option<(f64, f64)> {
        let (lo, hi) = self.parts.iter().flat_map(|p| &p.hull).fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
        );
        (hi.x >= lo.x).then_some((hi.x - lo.x, hi.y - lo.y))
    }

    /// The corners of its envelope.
    pub fn corners(&self) -> Vec<DVec2> {
        self.parts.iter().flat_map(|p| p.hull.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Column, Element, Level, Profile};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
        vec![
            DVec2::new(x0, y0),
            DVec2::new(x1, y0),
            DVec2::new(x1, y1),
            DVec2::new(x0, y1),
        ]
    }

    /// The model of George's shelter: 8,2 × 3,68 m of roof on posts.
    fn model(posts: &[(f64, f64)], roofs: &[Vec<DVec2>], paved: &[Vec<DVec2>]) -> Model {
        let level = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 2.5,
            }),
        );
        let id: ElementId = level.id;
        let mut all = vec![level];
        for p in posts {
            all.push(Element::new(
                "Post",
                ElementKind::Column(Column::new(
                    id,
                    DVec2::new(p.0, p.1),
                    Profile::Rectangle {
                        width: 0.08,
                        depth: 0.08,
                    },
                )),
            ));
        }
        for r in roofs {
            let mut roof = creabim_core::Roof::new(id, r.clone(), creabim_core::RoofShape::Flat);
            roof.overhang = 0.0;
            all.push(Element::new("Roof", ElementKind::Roof(roof)));
        }
        for p in paved {
            all.push(Element::new(
                "Paving",
                ElementKind::Site(creabim_core::site::Site::area(
                    id,
                    p.clone(),
                    0.1,
                    Default::default(),
                )),
            ));
        }
        Model::from_elements(all).unwrap()
    }

    #[test]
    fn a_shelter_covers_the_envelope_of_its_columns_not_its_eaves() {
        let posts = [(0.0, 0.0), (8.0, 0.0), (8.0, 3.5), (0.0, 3.5), (4.0, 3.5)];
        let m = model(&posts, &[rect(-0.5, -0.5, 8.5, 4.0)], &[]);
        let f = crate::summary::figures(&m);
        assert!((f.built_up - 8.08 * 3.58).abs() < 1e-6, "{}", f.built_up);
        let (w, d) = crate::summary::ground_extent(&m).unwrap();
        assert!((w - 8.08).abs() < 1e-9 && (d - 3.58).abs() < 1e-9);
        // without a roof drawn, and with one flush with the columns' axes
        for roof in [vec![], vec![rect(0.0, 0.0, 8.0, 3.5)]] {
            let a = of_columns(&model(&posts, &roof, &[])).unwrap().area();
            assert!((a - 8.08 * 3.58).abs() < 1e-6, "{a}");
        }
    }

    #[test]
    fn an_l_shape_and_two_shelters_are_not_filled_between() {
        let l = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 4.0),
            DVec2::new(4.0, 4.0),
            DVec2::new(4.0, 10.0),
            DVec2::new(0.0, 10.0),
        ];
        let posts = [
            (0.04, 0.04),
            (9.96, 0.04),
            (9.96, 3.96),
            (3.96, 3.96),
            (3.96, 9.96),
            (0.04, 9.96),
        ];
        let a = of_columns(&model(&posts, &[l], &[])).unwrap().area();
        assert!((a - 64.0).abs() < 1e-6, "{a}");
        // two shelters 20 m apart
        let two = [
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 3.0),
            (0.0, 3.0),
            (24.0, 0.0),
            (28.0, 0.0),
            (28.0, 3.0),
            (24.0, 3.0),
        ];
        let roofs = [rect(-0.1, -0.1, 4.1, 3.1), rect(23.9, -0.1, 28.1, 3.1)];
        let a = of_columns(&model(&two, &roofs, &[])).unwrap().area();
        assert!((a - 2.0 * 4.08 * 3.08).abs() < 1e-6, "{a}");
        // two roofs side by side over one shelter, no column between them
        let one = &two[..4];
        let roofs = [rect(-0.1, -0.1, 2.0, 3.1), rect(2.0, -0.1, 4.1, 3.1)];
        let a = of_columns(&model(one, &roofs, &[])).unwrap().area();
        assert!((a - 4.08 * 3.08).abs() < 1e-6, "{a}");
    }

    /// Paving running under the shelter is covered ground once.
    #[test]
    fn paving_under_the_shelter_is_not_counted_twice() {
        let posts = [(0.0, 0.0), (8.0, 0.0), (8.0, 3.5), (0.0, 3.5)];
        let roof = [rect(-0.04, -0.04, 8.04, 3.54)];
        let m = model(&posts, &roof, &[rect(-1.04, -1.04, 9.04, 3.54)]);
        let f = crate::summary::figures(&m);
        let built = 8.08 * 3.58;
        assert!((f.paved - 10.08 * 4.58).abs() < 1e-6);
        assert!((f.paved_under - built).abs() < 1e-6, "{}", f.paved_under);
        assert!((f.covered() - 10.08 * 4.58).abs() < 1e-6);
        let d = crate::sitetables::area_data(&m);
        assert!(
            d.areas.iter().any(|r| r.1.contains("46.17")),
            "{:?}",
            d.areas
        );
        // beside it, both count whole
        let m = model(&posts, &roof, &[rect(20.0, 0.0, 22.0, 2.0)]);
        let f = crate::summary::figures(&m);
        assert!(f.paved_under.abs() < 1e-9);
        assert!((f.covered() - built - 4.0).abs() < 1e-6);
    }

    /// A house with walls keeps its own figure, its porch posts aside.
    #[test]
    fn a_house_with_walls_is_measured_by_them() {
        let m = creabim_core::starter::starter_house();
        let f = crate::summary::figures(&m);
        assert!(f.built_up > 10.0 && f.paved_under == 0.0);
        assert!((f.covered() - f.built_up - f.paved).abs() < 1e-9);
    }
}
