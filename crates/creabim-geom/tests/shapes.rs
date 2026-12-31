//! Walls with an outline and a lean of their own, roofs of single planes
//! and stairs of drawn steps (George 2026-12-21): their bodies are as big
//! as the take-off says and cut right.

use creabim_core::members::{Roof, RoofShape, Stair, StairShape};
use creabim_core::wallshape::WallShape;
use creabim_core::{roofplanes, takeoff};
use creabim_core::{Element, ElementId, ElementKind, Level, Model, Transaction, Wall};
use glam::DVec2;

fn v(x: f64, y: f64) -> DVec2 {
    DVec2::new(x, y)
}

fn with(kind: impl Fn(ElementId) -> ElementKind) -> (Model, ElementId) {
    let mut m = Model::new();
    let level = Element::new(
        "1.NP",
        ElementKind::Level(Level {
            elevation: 0.0,
            height: 3.0,
        }),
    );
    let e = Element::new("E", kind(level.id));
    let id = e.id;
    Transaction::new("t")
        .insert(level)
        .insert(e)
        .apply(&mut m)
        .unwrap();
    (m, id)
}

fn wall(shape: WallShape, length: f64) -> (Model, ElementId) {
    with(|l| {
        let mut w = Wall::new(l, v(0.0, 0.0), v(length, 0.0), 0.3, 3.0);
        w.shape = Some(Box::new(shape.clone()));
        ElementKind::Wall(w)
    })
}

fn volume(m: &Model, id: ElementId) -> f64 {
    creabim_geom::build_scene(m)
        .iter()
        .filter(|i| i.id == id)
        .map(|i| i.mesh.volume())
        .sum()
}

/// Area and volume by the take-off.
fn taken(m: &Model, id: ElementId) -> (f64, f64) {
    takeoff::lines(m)
        .iter()
        .filter(|l| l.element == id)
        .fold((0.0, 0.0), |a, l| {
            (a.0 + l.quantity.area, a.1 + l.quantity.volume)
        })
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-3 * b.abs().max(1.0), "{a} is not {b}");
}

#[test]
fn a_gable_wall_with_a_broken_top_is_as_big_as_its_outline() {
    let (m, id) = wall(
        WallShape {
            top: vec![v(0.0, 2.5), v(0.3, 4.2), v(0.6, 5.0), v(1.0, 3.0)],
            ..Default::default()
        },
        8.0,
    );
    near(volume(&m, id), 31.88 * 0.3);
    near(taken(&m, id).0, 31.88);
    near(taken(&m, id).1, 31.88 * 0.3);
}

#[test]
fn a_dormers_cheek_runs_out_to_nothing() {
    let (m, id) = wall(
        WallShape {
            top: vec![v(0.0, 2.0), v(1.0, 2.0)],
            base: vec![v(0.0, 0.0), v(1.0, 2.0)],
            ..Default::default()
        },
        3.0,
    );
    near(volume(&m, id), 3.0 * 0.3);
    near(taken(&m, id).1, 3.0 * 0.3);
}

#[test]
fn a_base_steps_down_with_the_ground() {
    let (m, id) = wall(
        WallShape {
            base: vec![v(0.0, 0.0), v(0.5, 0.0), v(0.5, -0.6), v(1.0, -0.6)],
            ..Default::default()
        },
        8.0,
    );
    near(volume(&m, id), (8.0 * 3.0 + 4.0 * 0.6) * 0.3);
    near(taken(&m, id).0, 8.0 * 3.0 + 4.0 * 0.6);
}

#[test]
fn a_leaning_and_a_tapering_wall_are_as_big_as_the_take_off_says() {
    for lean in [[10.0, 10.0], [10.0, 7.0], [-2.0, 2.0]] {
        let (m, id) = wall(
            WallShape {
                lean,
                ..Default::default()
            },
            6.0,
        );
        near(volume(&m, id), taken(&m, id).1);
        let s = creabim_geom::build_scene(&m);
        let b = s.iter().find(|i| i.id == id).unwrap().mesh.bounds();
        assert!(b.is_some());
    }
}

#[test]
fn a_roof_plane_set_higher_keeps_the_roofs_size() {
    let make = |up: Option<f64>| {
        with(|l| {
            let mut r = Roof::new(
                l,
                vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 7.0), v(0.0, 7.0)],
                RoofShape::Gable,
            );
            r.base_offset = 3.0;
            if let Some(up) = up {
                r.take_planes();
                let p = &mut r.planes.as_mut().unwrap()[1];
                let z = roofplanes::foot(p);
                roofplanes::set_foot(p, z + up);
                r.follow_planes();
            }
            ElementKind::Roof(r)
        })
    };
    let (plain, a) = make(None);
    let was = volume(&plain, a);
    for up in [0.0, 0.8] {
        let (m, id) = make(Some(up));
        near(volume(&m, id), was);
        near(taken(&m, id).0, taken(&plain, a).0);
        near(taken(&m, id).1, taken(&plain, a).1);
    }
}

/// The concrete with which a stair's flights run on into its landing.
fn joints(s: &Stair, rise: f64) -> f64 {
    use creabim_core::stairjoint::flight_profile;
    let lay = s.layout(rise);
    if lay.landings.is_empty() {
        return 0.0;
    }
    let (r, th) = (lay.riser, s.waist.max(lay.riser));
    let area = |n, below, above| {
        let p = flight_profile(n, r, s.tread, s.waist, below, above);
        creabim_core::polygon::signed_area2(&p) / 2.0
    };
    let (n0, n1) = (lay.flights[0].risers, lay.flights[1].risers);
    let up = area(n0, None, Some((th, s.width))) - area(n0, None, None);
    let on = area(n1, Some(th), None) - area(n1, None, None);
    s.width * (up + on)
}

#[test]
fn a_stair_of_drawn_steps_is_the_stair_it_was() {
    for shape in [StairShape::Straight, StairShape::L, StairShape::U] {
        let make = |own: bool| {
            with(|l| {
                let mut s = Stair::new(l, v(0.0, 0.0), 90.0);
                s.shape = shape;
                if shape == StairShape::Straight {
                    s.landing = None;
                }
                s.height = Some(3.0);
                if own {
                    s.take_steps(3.0);
                    s.follow_steps();
                }
                ElementKind::Stair(s)
            })
        };
        let ((a, ia), (b, ib)) = (make(false), make(true));
        // the same body, to how the flights meet the landing: a laid out
        // stair's waist runs on into the landing's slab, one of drawn
        // steps only touches it
        let joints = match &a.get(ia).unwrap().kind {
            ElementKind::Stair(s) => joints(s, 3.0),
            _ => unreachable!(),
        };
        assert_eq!(joints > 0.0, shape != StairShape::Straight);
        let (was, now) = (volume(&a, ia) - joints, volume(&b, ib));
        let most = if shape == StairShape::Straight {
            1e-3
        } else {
            0.03
        };
        assert!(
            (now / was - 1.0).abs() < most,
            "{shape:?}: {now}, was {was}"
        );
        // the take-off counts the first step down through the floor
        let t = taken(&b, ib).1;
        assert!((t / now - 1.0).abs() < 0.04, "{shape:?}: {t}, drawn {now}");
    }
}
