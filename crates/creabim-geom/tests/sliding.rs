//! Sliding doors (George 2026-12-29): along the wall and into a pocket,
//! in a plan, in 3D, in the take-off and under a lintel.

use creabim_core::joinery::{apply_door, DoorFrame, DoorSpec};
use creabim_core::sliding::{issues, SlideKind, SlidingDoor};
use creabim_core::*;
use creabim_geom::opening::{leaf_boxes, slide_leaves};
use creabim_geom::plan::plan_view;
use creabim_geom::PlanItem;
use glam::DVec2;

/// The sample house with the door `d` in a bare wall `t` thick and 6 m
/// long, off to the side: the model, its level, the wall and the door.
fn door_in(
    t: f64,
    slide: Option<SlidingDoor>,
    flip: bool,
) -> (Model, ElementId, ElementId, ElementId) {
    let mut doc = Document::from_model(sample::sample_house());
    let was = doc
        .model()
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door))
        .unwrap()
        .clone();
    let level = doc.model().levels().next().unwrap().0.id;
    let (a, b) = (DVec2::new(100.0, 0.0), DVec2::new(106.0, 0.0));
    let wall = Element::new(
        "Partition",
        ElementKind::Wall(Wall::new(level, a, b, t, 3.0)),
    );
    let host = wall.id;
    let ElementKind::Opening(mut o) = was.kind else {
        unreachable!()
    };
    (o.host, o.offset, o.sill, o.flip_hand) = (host, 2.5, 0.0, flip);
    let mut spec = DoorSpec::fitting(DoorFrame::Lining, 0.9, 2.02);
    spec.slide = slide;
    apply_door(&mut o, spec);
    let door = Element::new("Sliding", ElementKind::Opening(o));
    let id = door.id;
    doc.commit(Transaction::new("t").insert(wall).insert(door))
        .unwrap();
    (doc.model().clone(), level, host, id)
}

fn opening(m: &Model, id: ElementId) -> &Opening {
    match &m.get(id).unwrap().kind {
        ElementKind::Opening(o) => o,
        _ => unreachable!(),
    }
}

fn pocket() -> SlidingDoor {
    SlidingDoor::default()
}

/// The area the plan cuts of wall `host`.
fn cut_area(m: &Model, level: ElementId, host: ElementId) -> f64 {
    plan_view(m, level, 1.0)
        .items
        .iter()
        .filter_map(|i| match i {
            PlanItem::Fill { id, points, .. } if *id == host => {
                Some(polygon::signed_area2(points).abs() / 2.0)
            }
            _ => None,
        })
        .sum()
}

#[test]
fn a_pocket_hollows_its_wall_in_plan_and_3d() {
    let (m, level, host, id) = door_in(0.125, Some(pocket()), false);
    let o = opening(&m, id);
    assert!((o.width - 0.86).abs() < 1e-9, "{}", o.width);
    // 865 of the wall hollow, 100 deep, beside the 860 of the opening
    let solid = (6.0 - 0.86) * 0.125 - 0.865 * 0.1;
    let got = cut_area(&m, level, host);
    assert!((got - solid).abs() < 1e-6, "{got} {solid}");
    let ElementKind::Wall(w) = &m.get(host).unwrap().kind else {
        unreachable!()
    };
    let volume = |os: &[&Opening]| {
        creabim_geom::wall::wall_mesh(w, 0.0, os, &WallEnds::default(), None).volume()
    };
    let voids: f64 = o.pocket_voids(w).iter().map(|v| v.volume()).sum();
    assert!(voids > 0.17, "{voids}");
    let (whole, holed) = (volume(&[]), volume(&[o]));
    let opening = o.width * o.height * w.thickness;
    assert!(
        (whole - holed - opening - voids).abs() < 1e-4,
        "{whole} {holed}"
    );
}

#[test]
fn a_sliding_leaf_goes_the_way_its_hand_says_and_swings_nowhere() {
    for (flip, dir) in [(false, -1.0), (true, 1.0)] {
        for kind in SlideKind::ALL {
            let s = SlidingDoor { kind, ..pocket() };
            let (m, level, host, id) = door_in(0.125, Some(s), flip);
            let o = opening(&m, id);
            let ElementKind::Wall(w) = &m.get(host).unwrap().kind else {
                unreachable!()
            };
            assert!(leaf_boxes(o, w, None).is_empty());
            let l = slide_leaves(o, w, None);
            assert_eq!(l.len(), 1);
            assert!(((l[0].open.0 - l[0].shut.0) - dir * 0.8).abs() < 1e-9);
            // in the wall, or clear of its face
            let inside = l[0].y.0 > -0.0625 && l[0].y.1 < 0.0625;
            let clear = l[0].y.0 > 0.0625 || l[0].y.1 < -0.0625;
            assert_eq!(
                (inside, clear),
                (kind == SlideKind::Pocket, kind == SlideKind::OnWall)
            );
            // the open leaf lies in its pocket
            if kind == SlideKind::Pocket {
                let v = o.pocket_voids(w)[0];
                let (a, b) = (o.offset + l[0].open.0, o.offset + l[0].open.1);
                assert!(if flip { b <= v.u.1 } else { a >= v.u.0 }, "{a} {b} {v:?}");
            }
            let arcs = plan_view(&m, level, 1.0)
                .items
                .iter()
                .filter(|i| matches!(i, PlanItem::Arc { id: x, .. } if *x == id))
                .count();
            assert_eq!(arcs, 0);
        }
    }
}

#[test]
fn a_lintel_spans_the_whole_rough_opening_of_a_pocket() {
    let (m, _, _, id) = door_in(0.125, Some(pocket()), false);
    let o = opening(&m, id);
    let r = o.structural();
    assert!((r.width - 1.785).abs() < 1e-9 && (r.height - 2.08).abs() < 1e-9);
    // the case with 20 mm to spare on both sides
    assert!((r.offset - (o.offset - 0.865 - 0.02)).abs() < 1e-9);
    let e = masonry::cast_lintel(&m, id).unwrap();
    let ElementKind::Beam(b) = &e.kind else {
        unreachable!()
    };
    assert!(b.length() > 1.785);
}

#[test]
fn a_pocket_is_listed_and_taken_out_of_its_wall() {
    let (m, _, host, id) = door_in(0.125, Some(pocket()), false);
    let (plain, _, was, _) = door_in(0.125, None, false);
    let lines = takeoff::lines(&m);
    let l = lines
        .iter()
        .find(|l| l.element == id && l.category == "Door pockets");
    assert_eq!(l.unwrap().quantity.count, 1);
    let volume = |m: &Model, w: ElementId| takeoff::whole_of(m, m.get(w).unwrap()).unwrap().volume;
    assert!(volume(&m, host) < volume(&plain, was) - 0.1);
}

#[test]
fn what_a_pocket_lacks_is_said() {
    let (m, _, _, id) = door_in(0.125, Some(pocket()), false);
    assert_eq!(issues(&m, opening(&m, id)), vec![]);
    // too thin a wall
    let (m, _, _, id) = door_in(0.1, Some(pocket()), false);
    assert_eq!(issues(&m, opening(&m, id)).len(), 1);
    // no room beside it
    let (mut m, _, _, id) = door_in(0.125, Some(pocket()), false);
    let e = m.get(id).unwrap().clone();
    let mut near = e.clone();
    if let ElementKind::Opening(o) = &mut near.kind {
        o.offset = 0.3;
    }
    Transaction::new("t")
        .replace(e, near)
        .apply(&mut m)
        .unwrap();
    assert_eq!(issues(&m, opening(&m, id)).len(), 1);
    // kept clear of the end when it is moved
    let mut o = opening(&m, id).clone();
    walls::clamp_opening(&m, &mut o);
    assert!(o.offset > 0.88, "{}", o.offset);
}

#[test]
fn lists_give_the_real_leaf_not_the_passage() {
    let (m, _, _, id) = door_in(0.125, Some(pocket()), false);
    let o = opening(&m, id);
    let mm = |v: f64| format!("{:.0}", v * 1000.0);
    let text = joinery::leaf_size_text(o, o.door.as_ref().unwrap(), &mm);
    assert_eq!(text, "850 × 1985");
}
