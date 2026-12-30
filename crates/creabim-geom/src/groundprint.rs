//! The ground the proposed building covers, to the exact faces of what
//! bounds it: what the walls of its first storey above ground enclose and
//! its roofed entrances and terraces to the outer faces of their columns,
//! or, without walls, the envelope of its columns ([`crate::openprint`]).
//! STN 73 4055 bounds the half-open parts by the outer faces of their
//! upright members, so neither a slab under them nor the eaves past them
//! matter (George 2026-12-30: the entrance and the terrace of RD Sklenár,
//! under its roof, were left out of its built-up area).

use crate::openprint::{area_at, OpenPrint};
use crate::summary::Footprint;
use creabim_core::{ElementKind, Model, Wall};
use glam::DVec2;

/// See the module's words.
pub struct GroundPrint {
    /// The walls of the storey, each to its faces.
    walls: Vec<Vec<DVec2>>,
    /// What lies inside them, on a grid: which side of a wall is the
    /// house. The faces themselves come from `walls`.
    rooms: Option<Footprint>,
    /// The covered parts on columns.
    open: Option<OpenPrint>,
}

impl GroundPrint {
    /// None for a model with neither walls nor columns above ground.
    pub fn of(model: &Model) -> Option<GroundPrint> {
        let Some(level) = crate::summary::first_walled(model) else {
            let open = crate::openprint::of_columns(model)?;
            return Some(GroundPrint {
                walls: vec![],
                rooms: None,
                open: Some(open),
            });
        };
        // as joined with their neighbours, so a corner is neither short
        // nor sticks out
        let ends = creabim_core::joins::wall_joins(model);
        let here: Vec<(&Wall, Vec<DVec2>)> = model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.level == level => {
                    let ends = ends.get(&e.id).cloned().unwrap_or_default();
                    Some((w, ends.footprint(w).to_vec()))
                }
                _ => None,
            })
            .collect();
        let walls: Vec<Vec<DVec2>> = here.iter().map(|w| w.1.clone()).collect();
        let faces: Vec<&Wall> = here.iter().map(|w| w.0).collect();
        let mut print = GroundPrint {
            rooms: Footprint::of(&faces).map(|f| f.trimmed(&walls)),
            walls,
            open: None,
        };
        let inside = |p: DVec2| print.rooms.as_ref().is_some_and(|r| r.contains(p));
        let open = crate::openprint::of_porches(model, level, &print.walls, inside);
        print.open = open;
        Some(print)
    }

    /// What of it are roofed parts on columns beside its walls, m².
    pub fn porches(&self) -> f64 {
        if self.open.is_none() || self.walls.is_empty() {
            return 0.0;
        }
        let walled: Vec<&[DVec2]> = self.walls.iter().map(|w| w.as_slice()).collect();
        let house = area_at(&walled, |f, p| {
            f.iter().any(|x| *x) || self.rooms.as_ref().is_some_and(|r| r.contains(p))
        });
        (self.area() - house).max(0.0)
    }

    /// The covered area, m².
    pub fn area(&self) -> f64 {
        self.area_in(&[], |_| true)
    }

    /// How much of it lies where `pick` says, given which of `polys` a
    /// point lies in, m².
    pub fn area_in(&self, polys: &[&[DVec2]], pick: impl Fn(&[bool]) -> bool) -> f64 {
        let n = polys.len();
        let mut all: Vec<&[DVec2]> = polys.to_vec();
        all.extend(self.walls.iter().map(|w| w.as_slice()));
        let parts = all.len();
        if let Some(o) = &self.open {
            all.extend(o.outlines());
        }
        area_at(&all, |f, p| {
            pick(&f[..n])
                && (f[n..parts].iter().any(|x| *x)
                    || self.rooms.as_ref().is_some_and(|r| r.contains(p))
                    || self.open.as_ref().is_some_and(|o| o.holds(&f[parts..])))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Column, Element, ElementId, Level, Profile, Roof, RoofShape, Slab};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
        creabim_core::polygon::rectangle(DVec2::new(x0, y0), DVec2::new(x1, y1))
    }

    /// A house of 10 × 8 m over its walls' faces, its roof reaching to
    /// `roof`, with posts of 0,3 × 0,3 m at `posts`.
    fn house(roof: Vec<DVec2>, posts: &[(f64, f64)]) -> (Model, ElementId) {
        let level = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let id = level.id;
        let c = rect(0.2, 0.2, 9.8, 7.8);
        let mut all = vec![level];
        for i in 0..4 {
            let w = Wall::new(id, c[i], c[(i + 1) % 4], 0.4, 3.0);
            all.push(Element::new("Wall", ElementKind::Wall(w)));
        }
        for p in posts {
            let post = Profile::Rectangle {
                width: 0.3,
                depth: 0.3,
            };
            let c = Column::new(id, DVec2::new(p.0, p.1), post);
            all.push(Element::new("Post", ElementKind::Column(c)));
        }
        let mut r = Roof::new(id, roof, RoofShape::Flat);
        r.overhang = 0.0;
        all.push(Element::new("Roof", ElementKind::Roof(r)));
        (Model::from_elements(all).unwrap(), id)
    }

    fn built(m: &Model) -> f64 {
        crate::summary::figures(m).built_up
    }

    #[test]
    fn a_roofed_terrace_counts_to_the_outer_faces_of_its_columns() {
        // the walls alone, to the millimetre; the eaves do not count
        let eaves = rect(-0.6, -0.6, 10.6, 8.6);
        assert!((built(&house(eaves, &[]).0) - 80.0).abs() < 1e-6);
        // a terrace along the east wall and an entrance at the west one
        let wide = rect(-2.6, -0.6, 13.6, 8.6);
        let posts = [
            (12.85, 0.15),
            (12.85, 4.0),
            (12.85, 7.85),
            (-1.85, 1.15),
            (-1.85, 3.85),
        ];
        let (m, id) = house(wide.clone(), &posts);
        let want = 80.0 + 3.0 * 8.0 + 2.0 * 3.0;
        assert!((built(&m) - want).abs() < 1e-6, "{}", built(&m));
        // a slab under it changes nothing
        let mut with = m.clone();
        let mut s = Slab::new(id, rect(10.0, 0.0, 13.0, 8.0), 0.2);
        s.top_offset = 0.0;
        creabim_core::Transaction::new("t")
            .insert(Element::new("Slab", ElementKind::Slab(s)))
            .apply(&mut with)
            .unwrap();
        assert!((built(&with) - want).abs() < 1e-6);
        // paving under the terrace counts once
        let paved =
            creabim_core::site::Site::area(id, rect(10.0, 0.0, 15.0, 8.0), 0.1, Default::default());
        creabim_core::Transaction::new("t")
            .insert(Element::new("Paving", ElementKind::Site(paved)))
            .apply(&mut with)
            .unwrap();
        let f = crate::summary::figures(&with);
        assert!((f.paved - 40.0).abs() < 1e-6 && (f.paved_under - 24.0).abs() < 1e-6);
        assert!((f.covered() - want - 16.0).abs() < 1e-6);
        // posts of a pergola the roof does not reach are not the house's
        let (m, _) = house(rect(-0.6, -0.6, 10.6, 8.6), &[(12.85, 0.15), (12.85, 7.85)]);
        assert!((built(&m) - 80.0).abs() < 1e-6);
    }

    #[test]
    fn walls_drawn_on_their_inner_faces_measure_the_same() {
        // the ends drawn past or short of each other's middle lines: the
        // corners still end at the outer faces (RD Baláž measured 0,29 m²
        // too much by the squares its walls' ends stuck out)
        let level = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let id = level.id;
        let p = DVec2::new;
        let lines = [
            (p(-0.0, 0.0775), p(14.675, 0.0775)),
            (p(14.5975, 0.0), p(14.5975, 11.85)),
            (p(14.675, 11.7725), p(0.0, 11.7725)),
            (p(0.0775, 11.85), p(0.0775, 0.0)),
        ];
        let walls = lines.map(|(a, b)| {
            let w = Wall::new(id, a, b, 0.465, 3.0);
            Element::new("Wall", ElementKind::Wall(w))
        });
        let m = Model::from_elements(std::iter::once(level).chain(walls)).unwrap();
        assert!(
            (built(&m) - 14.985 * 12.16).abs() < 1e-6,
            "{} {}",
            built(&m),
            14.985 * 12.16
        );
    }

    #[test]
    fn an_l_shaped_roof_leaves_its_open_corner_out() {
        // a terrace along the east and the north, the corner uncovered
        let roof = vec![
            DVec2::new(-0.5, -0.5),
            DVec2::new(13.0, -0.5),
            DVec2::new(13.0, 8.0),
            DVec2::new(10.0, 8.0),
            DVec2::new(10.0, 11.0),
            DVec2::new(-0.5, 11.0),
        ];
        let posts = [(12.85, 0.15), (12.85, 7.85), (0.15, 10.85), (9.85, 10.85)];
        let (m, _) = house(roof, &posts);
        let want = 80.0 + 24.0 + 30.0;
        assert!((built(&m) - want).abs() < 1e-6, "{}", built(&m));
    }
}
