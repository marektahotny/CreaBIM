//! Drawn shapes through IFC (George 2026-12-21): a wall's own outline and
//! lean, a roof's own planes and a stair's drawn steps come back editable.

use creabim_core::members::{Roof, RoofShape, Stair, StairShape};
use creabim_core::wallshape::WallShape;
use creabim_core::{roofplanes, Element, ElementKind, Level, Model, Transaction, Wall};
use glam::DVec2;

#[test]
fn drawn_shapes_come_back_from_ifc() {
    let v = DVec2::new;
    let level = Element::new(
        "1.NP",
        ElementKind::Level(Level {
            elevation: 0.0,
            height: 3.0,
        }),
    );
    let l = level.id;
    let top = vec![v(0.0, 2.5), v(0.3, 4.2), v(0.6, 5.0), v(1.0, 3.0)];
    let mut kinds = vec![];
    for lean in [[0.0, 0.0], [10.0, 6.0]] {
        let mut w = Wall::new(l, v(0.0, lean[0]), v(8.0, lean[0]), 0.3, 5.0);
        w.shape = Some(Box::new(WallShape {
            top: top.clone(),
            base: vec![v(0.0, 0.0), v(0.5, 0.0), v(0.5, 0.4), v(1.0, 0.4)],
            lean,
        }));
        kinds.push(ElementKind::Wall(w));
    }
    let mut r = Roof::new(
        l,
        vec![v(0.0, 20.0), v(10.0, 20.0), v(10.0, 27.0), v(0.0, 27.0)],
        RoofShape::Gable,
    );
    r.take_planes();
    let p = &mut r.planes.as_mut().unwrap()[1];
    let z = roofplanes::foot(p);
    roofplanes::set_foot(p, z + 0.8);
    r.follow_planes();
    kinds.push(ElementKind::Roof(r));
    let mut s = Stair::new(l, v(20.0, 0.0), 90.0);
    s.shape = StairShape::L;
    s.height = Some(3.0);
    s.take_steps(3.0);
    s.follow_steps();
    kinds.push(ElementKind::Stair(s));

    let mut tx = Transaction::new("t").insert(level);
    let es: Vec<Element> = kinds.into_iter().map(|k| Element::new("E", k)).collect();
    for e in &es {
        tx = tx.insert(e.clone());
    }
    let mut m = Model::new();
    tx.apply(&mut m).unwrap();
    let ifc = creabim_ifc::export_ifc4(&m, &creabim_ifc::ExportOptions::default());
    // the gable's peak isn't cut off
    assert!(ifc
        .lines()
        .filter(|l| l.contains("IFCEXTRUDEDAREASOLID"))
        .filter_map(|l| l.rsplit(',').next()?.trim_end_matches(");").parse().ok())
        .any(|depth: f64| (depth - 5.0).abs() < 1e-4));
    let back = creabim_ifc::import_ifc(&ifc).unwrap().model;
    for e in &es {
        match (&e.kind, &back.get(e.id).unwrap().kind) {
            (ElementKind::Wall(a), ElementKind::Wall(b)) => assert_eq!(a.shape, b.shape),
            (ElementKind::Roof(a), ElementKind::Roof(b)) => assert_eq!(a.planes, b.planes),
            (ElementKind::Stair(a), ElementKind::Stair(b)) => assert_eq!(a.drawn, b.drawn),
            (a, b) => panic!("{a:?} came back as {b:?}"),
        }
    }
}
