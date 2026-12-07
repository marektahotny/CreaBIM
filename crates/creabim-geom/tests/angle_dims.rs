//! A typed angle dimension turns one of its arms about the vertex (George
//! 2026-12-07), the walls joined to what turns following it.

use creabim_core::*;
use creabim_geom::annotate::{angle_driven, attach, resolve};
use creabim_geom::annotation::sweep;
use glam::DVec2;

fn wall(level: ElementId, name: &str, a: DVec2, b: DVec2) -> Element {
    Element::new(name, ElementKind::Wall(Wall::new(level, a, b, 0.3, 2.7)))
}

fn ends(doc: &Document, id: ElementId) -> (DVec2, DVec2) {
    match &doc.model().get(id).unwrap().kind {
        ElementKind::Wall(w) => (w.start, w.end),
        _ => unreachable!(),
    }
}

#[test]
fn typing_an_angle_turns_the_second_arm_and_its_joined_wall_follows() {
    let level = Element::new(
        "1. NP",
        ElementKind::Level(Level {
            elevation: 0.0,
            height: 2.7,
        }),
    );
    let lid = level.id;
    let plan = Element::new("Plan", ElementKind::View(View::plan(lid)));
    let pid = plan.id;
    let w1 = wall(lid, "W1", DVec2::ZERO, DVec2::new(5.0, 0.0));
    let w2 = wall(lid, "W2", DVec2::ZERO, DVec2::new(0.0, 4.0));
    let w3 = wall(lid, "W3", DVec2::new(0.0, 4.0), DVec2::new(5.0, 4.0));
    let (i1, i2, i3) = (w1.id, w2.id, w3.id);
    let mut doc = Document::new();
    doc.commit(
        Transaction::new("set up")
            .insert(level)
            .insert(plan)
            .insert(w1)
            .insert(w2)
            .insert(w3),
    )
    .unwrap();
    let ElementKind::View(v) = doc.model().get(pid).unwrap().kind.clone() else {
        unreachable!()
    };
    let d = Dimension::about(
        DimensionKind::Angular,
        pid,
        attach(doc.model(), &v, Some(i1), DVec2::ZERO),
        attach(doc.model(), &v, Some(i1), DVec2::new(2.0, 0.0)),
        attach(doc.model(), &v, Some(i2), DVec2::new(0.0, 2.0)),
        1.0,
    );
    let now = |doc: &Document| {
        let c = resolve(doc.model(), &v, d.center.as_ref().unwrap()).unwrap();
        let a = resolve(doc.model(), &v, &d.a).unwrap();
        let b = resolve(doc.model(), &v, &d.b).unwrap();
        sweep(c, a, b).to_degrees()
    };
    assert!((now(&doc) - 90.0).abs() < 1e-9);
    let w1_before = ends(&doc, i1);
    let tx = angle_driven(doc.model(), &v, &d, 80.0, &[]).unwrap();
    doc.commit(tx).unwrap();
    assert!((now(&doc) - 80.0).abs() < 1e-6, "{}", now(&doc));
    // the first arm stays, the second turned about the corner
    assert_eq!(ends(&doc, i1), w1_before);
    let (s2, e2) = ends(&doc, i2);
    assert!(s2.distance(DVec2::ZERO) < 1e-9);
    assert!((e2.length() - 4.0).abs() < 1e-9);
    assert!(((e2.y.atan2(e2.x)).to_degrees() - 80.0).abs() < 1e-6);
    // the wall joined to its far end went with it
    let (s3, e3) = ends(&doc, i3);
    assert!(s3.distance(e2) < 1e-9);
    assert_eq!(e3, DVec2::new(5.0, 4.0));
    // with the first arm's wall selected, that one turns instead
    let tx = angle_driven(doc.model(), &v, &d, 90.0, &[i1]).unwrap();
    doc.commit(tx).unwrap();
    assert!((now(&doc) - 90.0).abs() < 1e-6);
    let (_, e1) = ends(&doc, i1);
    assert!(((e1.y.atan2(e1.x)).to_degrees() + 10.0).abs() < 1e-6);
    // nothing to turn between free points, and no nonsense angles
    let free = Dimension::about(
        DimensionKind::Angular,
        pid,
        HostPoint::free(DVec2::ZERO),
        HostPoint::free(DVec2::X),
        HostPoint::free(DVec2::Y),
        1.0,
    );
    assert!(angle_driven(doc.model(), &v, &free, 45.0, &[]).is_err());
    assert!(angle_driven(doc.model(), &v, &d, 0.0, &[]).is_err());
    assert!(angle_driven(doc.model(), &v, &d, 400.0, &[]).is_err());
}

#[test]
fn a_turned_wall_between_two_walls_keeps_both_ends_against_their_faces() {
    let level = Element::new(
        "1. NP",
        ElementKind::Level(Level {
            elevation: 0.0,
            height: 2.7,
        }),
    );
    let lid = level.id;
    let plan = Element::new("Plan", ElementKind::View(View::plan(lid)));
    let pid = plan.id;
    // W2 runs from W1's face up to W3's face, square to both
    let w1 = wall(lid, "W1", DVec2::ZERO, DVec2::new(6.0, 0.0));
    let w2 = wall(lid, "W2", DVec2::new(3.0, 0.15), DVec2::new(3.0, 4.15));
    let w3 = wall(lid, "W3", DVec2::new(0.0, 4.3), DVec2::new(6.0, 4.3));
    let (i1, i2, i3) = (w1.id, w2.id, w3.id);
    let mut doc = Document::new();
    doc.commit(
        Transaction::new("set up")
            .insert(level)
            .insert(plan)
            .insert(w1)
            .insert(w2)
            .insert(w3),
    )
    .unwrap();
    let ElementKind::View(v) = doc.model().get(pid).unwrap().kind.clone() else {
        unreachable!()
    };
    let d = Dimension::about(
        DimensionKind::Angular,
        pid,
        attach(doc.model(), &v, Some(i1), DVec2::new(3.0, 0.0)),
        attach(doc.model(), &v, Some(i1), DVec2::new(5.0, 0.0)),
        attach(doc.model(), &v, Some(i2), DVec2::new(3.0, 2.0)),
        1.0,
    );
    let (b1, b3) = (ends(&doc, i1), ends(&doc, i3));
    let tx = angle_driven(doc.model(), &v, &d, 80.0, &[]).unwrap();
    doc.commit(tx).unwrap();
    let (s, e) = ends(&doc, i2);
    assert!((s.y - 0.15).abs() < 1e-9, "{s}");
    assert!((e.y - 4.15).abs() < 1e-9, "{e}");
    assert!((((e - s).y.atan2((e - s).x)).to_degrees() - 80.0).abs() < 1e-6);
    // the walls it stands against are not touched
    assert_eq!(ends(&doc, i1), b1);
    assert_eq!(ends(&doc, i3), b3);
}
