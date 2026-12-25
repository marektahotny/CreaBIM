//! Elements turned into free forms (George 2026-12-21): a gable wall with
//! a broken top, a roof plane at another height, a stair with an irregular
//! landing, and what stays true of them in the model.

use creabim_core::freeform::{self, Datum};
use creabim_core::sample::{layered_house, sample_house};
use creabim_core::{
    meshedit, takeoff, transform, Document, Element, ElementId, ElementKind, Model, Xform,
};
use creabim_geom::freeform::{body, convert, face_at, uncut};
use glam::{DVec2, DVec3};

fn find(m: &Model, f: impl Fn(&Element) -> bool) -> ElementId {
    m.iter().find(|e| f(e)).expect("in the sample").id
}

/// The house with one element of it turned into a free form.
fn freed(f: impl Fn(&Model, &Element) -> bool) -> (Document, ElementId) {
    freed_in(sample_house(), f)
}

fn freed_in(m: Model, f: impl Fn(&Model, &Element) -> bool) -> (Document, ElementId) {
    let mut doc = Document::from_model(m);
    let id = find(doc.model(), |e| f(doc.model(), e));
    let tx = convert(doc.model(), &[id]).unwrap();
    doc.commit(tx).unwrap();
    assert!(doc.model().get(id).unwrap().free.is_some());
    (doc, id)
}

/// A wall of its own height with a window or door in it.
fn plain_wall(m: &Model, e: &Element) -> bool {
    matches!(&e.kind, ElementKind::Wall(w)
        if w.curtain.is_none() && w.attach_top.is_empty() && !w.is_arc())
        && freeform::openings(m, e).0 > 0.1
}

fn area(m: &Model, id: ElementId) -> f64 {
    freeform::quantity(m, m.get(id).unwrap()).unwrap().area
}

fn heights(m: &Model, id: ElementId) -> (f64, f64) {
    creabim_geom::freeform::span(m, m.get(id).unwrap()).unwrap()
}

/// Its drawn volume.
fn drawn(m: &Model, id: ElementId) -> f64 {
    body(m, m.get(id).unwrap()).unwrap().volume()
}

/// A corner added in the middle of the wall's top, raised by `up`.
fn break_top(doc: &mut Document, id: ElementId, up: f64) {
    let ElementKind::Wall(w) = doc.model().get(id).unwrap().kind.clone() else {
        panic!("a wall")
    };
    doc.edit(id, "Break the top", |e| {
        let f = e.mesh_mut().unwrap();
        let (d, along) = (w.direction(), f.to_local(w.direction().perp().extend(0.0)));
        let m = &mut f.mesh;
        let top = m.vertices.iter().map(|v| v.z).fold(f64::MIN, f64::max);
        let mut at: Vec<u32> = (0..m.vertices.len() as u32)
            .filter(|v| (m.vertices[*v as usize].z - top).abs() < 1e-6)
            .collect();
        // the top edge on one side, its two ends
        let s = |v: &u32| m.vertices[*v as usize].truncate().dot(d);
        at.sort_by(|a, b| s(a).total_cmp(&s(b)));
        let first = at[0];
        let loops = m.faces.clone();
        let other = loops
            .iter()
            .flat_map(|f| (0..f.len()).map(move |i| (f[i], f[(i + 1) % f.len()])))
            .filter_map(|(a, b)| (a == first).then_some(b).or((b == first).then_some(a)))
            .filter(|v| at.contains(v))
            .max_by(|a, b| s(a).total_cmp(&s(b)))
            .unwrap();
        let new = meshedit::add_point(m, first, other, 0.5, Some(along));
        assert_eq!(new.len(), 2, "both sides of the wall");
        m.translate_vertices(&new, DVec3::Z * up);
    })
    .unwrap();
}

#[test]
fn turning_changes_nothing_that_is_measured_or_drawn() {
    for before in [sample_house(), layered_house()] {
        unchanged_when_turned(before);
    }
}

fn unchanged_when_turned(before: Model) {
    let lines = |m: &Model| {
        let mut l: Vec<(String, i64, i64)> = takeoff::lines(m)
            .into_iter()
            .map(|l| {
                let r = |v: f64| (v * 1e4).round() as i64;
                (
                    format!("{:?} {:?}", l.element, l.layer),
                    r(l.quantity.area),
                    r(l.quantity.volume),
                )
            })
            .collect();
        l.sort();
        l
    };
    let ids: Vec<ElementId> = before
        .iter()
        .filter(|e| freeform::refusal(&before, e).is_none())
        .map(|e| e.id)
        .collect();
    assert!(ids.len() > 5);
    let mut doc = Document::from_model(before.clone());
    let tx = convert(doc.model(), &ids).unwrap();
    doc.commit(tx).unwrap();
    assert_eq!(lines(&before), lines(doc.model()));
    for id in &ids {
        let (a, b) = (before.get(*id).unwrap(), doc.model().get(*id).unwrap());
        assert_eq!(
            (&a.name, &a.kind, &a.of_type),
            (&b.name, &b.kind, &b.of_type)
        );
        assert!(freeform::missing(b).is_empty(), "{}", a.name);
        assert!(!freeform::reshaped(b), "{}", a.name);
    }
    // the drawn whole is as big as it was
    let solid = |m: &Model| -> f64 {
        creabim_geom::scene::build_scene(m)
            .iter()
            .filter(|i| ids.contains(&i.id))
            .map(|i| i.mesh.volume())
            .sum()
    };
    let (a, b) = (solid(&before), solid(doc.model()));
    assert!((a - b).abs() < 0.01 * a, "{a} {b}");
    // one step back
    assert!(doc.undo());
    assert!(before.iter().eq(doc.model().iter()));
}

#[test]
fn a_gable_wall_gets_a_broken_top_and_keeps_its_windows() {
    let (mut doc, id) = freed(plain_wall);
    let ElementKind::Wall(w) = doc.model().get(id).unwrap().kind.clone() else {
        panic!("a wall")
    };
    let (a, v, top) = (
        area(doc.model(), id),
        drawn(doc.model(), id),
        heights(doc.model(), id).1,
    );
    break_top(&mut doc, id, 1.0);
    let more = area(doc.model(), id) - a;
    // half its length times the rise; its ends may be mitred
    assert!((more - w.length() / 2.0).abs() < w.thickness, "{more}");
    assert!((heights(doc.model(), id).1 - top - 1.0).abs() < 1e-6);
    let grown = drawn(doc.model(), id) - v;
    // the mitres at its ends leave the new top slightly twisted
    let off = grown - more * w.thickness;
    assert!(off.abs() < w.thickness * w.thickness / 2.0, "{off}");
    // as thick as it was: nothing to type
    let e = doc.model().get(id).unwrap();
    assert!(freeform::missing(e).is_empty());
    // a window added now is cut out of it
    let whole = uncut(doc.model(), e).unwrap().volume();
    let (open, _) = freeform::openings(doc.model(), e);
    assert!(open > 0.1 && whole > drawn(doc.model(), id) + 0.5 * open * w.thickness);
}

#[test]
fn it_moves_with_its_storey_and_a_tied_top_with_the_one_above() {
    let (mut doc, id) = freed(plain_wall);
    let level = creabim_core::levels::level_of(&doc.model().get(id).unwrap().kind).unwrap();
    let own = doc.model().level(level).unwrap().elevation;
    let above = find(
        doc.model(),
        |e| matches!(&e.kind, ElementKind::Level(l) if l.elevation > own),
    );
    doc.edit(id, "own height", |e| e.free.as_mut().unwrap().top = None)
        .unwrap();
    let (lo, hi) = heights(doc.model(), id);
    let raise = |doc: &mut Document, l: ElementId, by: f64| {
        doc.edit(l, "raise", |e| {
            if let ElementKind::Level(l) = &mut e.kind {
                l.elevation += by;
            }
        })
        .unwrap();
    };
    // its own height stays
    raise(&mut doc, above, 0.5);
    let now = heights(doc.model(), id);
    assert!((now.0 - lo).abs() < 1e-6 && (now.1 - hi).abs() < 1e-6);
    // tied, the top goes along
    let tie = freeform::tie(doc.model(), doc.model().get(id).unwrap(), above);
    doc.edit(id, "tie", |e| e.free.as_mut().unwrap().top = tie)
        .unwrap();
    raise(&mut doc, above, 0.3);
    let now = heights(doc.model(), id);
    assert!((now.0 - lo).abs() < 1e-6 && (now.1 - hi - 0.3).abs() < 1e-6);
    doc.undo();
    assert!((heights(doc.model(), id).1 - hi).abs() < 1e-6);
    // and all of it with its own storey
    doc.edit(id, "own height", |e| e.free.as_mut().unwrap().top = None)
        .unwrap();
    raise(&mut doc, level, 0.2);
    let now = heights(doc.model(), id);
    assert!((now.0 - lo - 0.2).abs() < 1e-6 && (now.1 - hi - 0.2).abs() < 1e-6);
}

#[test]
fn a_move_takes_the_body_along_and_the_way_back_is_open() {
    let (mut doc, id) = freed(plain_wall);
    break_top(&mut doc, id, 0.7);
    let v = drawn(doc.model(), id);
    let middle = |m: &Model| {
        let t = uncut(m, m.get(id).unwrap()).unwrap();
        t.positions
            .iter()
            .fold(DVec3::ZERO, |a, p| a + DVec3::from(p.map(f64::from)))
            / t.positions.len() as f64
    };
    let was = middle(doc.model());
    let by = DVec3::new(20.0, -3.0, 0.0);
    let moved = transform::transformed(doc.model(), doc.model().get(id).unwrap(), &Xform::Move(by))
        .unwrap();
    doc.edit(id, "move", |e| *e = moved.clone()).unwrap();
    assert!((middle(doc.model()) - was - by).length() < 1e-4);
    // its line shifted by a tool that knows nothing of bodies
    doc.edit(id, "shift", |e| {
        if let ElementKind::Wall(w) = &mut e.kind {
            w.start += DVec2::X;
            w.end += DVec2::X;
        }
    })
    .unwrap();
    assert!((middle(doc.model()) - was - by - DVec3::X).length() < 1e-4);
    assert!((drawn(doc.model(), id) - v).abs() < 1e-3 * v);
    let tx = freeform::restore(doc.model(), &[id]);
    doc.commit(tx).unwrap();
    assert!(doc.model().get(id).unwrap().free.is_none());
}

#[test]
fn a_roof_plane_raised_asks_for_what_its_build_up_no_longer_says() {
    let (mut doc, id) = freed_in(layered_house(), |_, e| {
        matches!(e.kind, ElementKind::Roof(_))
    });
    let e = doc.model().get(id).unwrap();
    let plain = creabim_core::thermal::of_element(doc.model(), e).and_then(|t| t.u);
    let m = e.mesh().unwrap().clone();
    // the biggest plane looking up, 20 cm higher: its thickness grows
    let top = (0..m.mesh.faces.len())
        .filter(|f| m.mesh.face_normal(*f).z > 0.1)
        .max_by(|a, b| {
            let size = |f: usize| -> f64 {
                m.mesh
                    .face_triangles(f)
                    .iter()
                    .map(|t| {
                        let [a, b, c] = t.map(|v| m.mesh.vertices[v as usize]);
                        (b - a).cross(c - a).length()
                    })
                    .sum()
            };
            size(*a).total_cmp(&size(*b))
        })
        .unwrap();
    doc.edit(id, "raise", |e| {
        let m = &mut e.mesh_mut().unwrap().mesh;
        let vs = m.faces[top].clone();
        m.translate_vertices(&vs, DVec3::Z * 0.2);
    })
    .unwrap();
    let e = doc.model().get(id).unwrap();
    assert_eq!(
        freeform::missing(e),
        [Datum::Thickness, Datum::U, Datum::Weight]
    );
    // the model check lists it with what it lacks
    let found = creabim_core::checks::hand_edited(doc.model());
    let own = found.iter().find(|h| h.id == id).unwrap();
    assert!(own.from.is_none() && own.missing.len() == 3);
    // until it is typed the original U is taken, then the typed one
    let u = |m: &Model| creabim_core::thermal::of_element(m, m.get(id).unwrap()).and_then(|t| t.u);
    assert_eq!(u(doc.model()), plain);
    doc.edit(id, "type", |e| {
        let d = &mut e.free.as_mut().unwrap().data;
        (d.thickness, d.weight) = (Some(0.35), Some(1.2));
        d.area = Some(77.0);
    })
    .unwrap();
    let e = doc.model().get(id).unwrap();
    assert_eq!(freeform::missing(e), [Datum::U]);
    assert_eq!(freeform::thickness(e), Some(0.35));
    assert_eq!(area(doc.model(), id), 77.0);
}

#[test]
fn a_stairs_landing_takes_any_outline() {
    let house = sample_house();
    let level = house.levels().next().unwrap().0.id;
    let mut s = creabim_core::Stair::new(level, DVec2::new(20.0, 0.0), 0.0);
    s.shape = creabim_core::members::StairShape::L;
    let e = Element::new("Stair", ElementKind::Stair(s));
    let house = Model::from_elements(house.iter().cloned().chain([e])).unwrap();
    let (mut doc, id) = freed_in(house, |_, e| matches!(e.kind, ElementKind::Stair(_)));
    let v = drawn(doc.model(), id);
    let e = doc.model().get(id).unwrap();
    let m = &e.mesh().unwrap().mesh;
    let high = m.vertices.iter().map(|p| p.z).fold(f64::MIN, f64::max);
    let corner = (0..m.vertices.len() as u32)
        .find(|v| (m.vertices[*v as usize].z - high).abs() < 1e-6)
        .unwrap();
    let vs = meshedit::behind(m, &[corner], DVec3::Z);
    doc.edit(id, "pull the corner", |e| {
        e.mesh_mut()
            .unwrap()
            .mesh
            .translate_vertices(&vs, DVec3::new(0.3, 0.2, 0.0));
    })
    .unwrap();
    assert!((drawn(doc.model(), id) - v).abs() > 1e-3);
    // it is still the stair of the schedules
    let e = doc.model().get(id).unwrap();
    assert!(matches!(e.kind, ElementKind::Stair(_)) && freeform::missing(e).is_empty());
}

#[test]
fn a_face_is_found_under_a_point_of_its_picture() {
    let (doc, id) = freed(plain_wall);
    let e = doc.model().get(id).unwrap();
    let m = &e.mesh().unwrap().mesh;
    let whole = uncut(doc.model(), e).unwrap();
    for t in whole.indices.chunks_exact(3) {
        let p = [t[0], t[1], t[2]].map(|i| DVec3::from(whole.positions[i as usize].map(f64::from)));
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
        let f = face_at(doc.model(), e, (p[0] + p[1] + p[2]) / 3.0, n).unwrap();
        assert!(m.face_normal(f).dot(n) > 0.999);
    }
}

#[test]
fn what_the_program_shapes_is_refused_with_the_reason() {
    let m = sample_house();
    let room = find(&m, |e| matches!(e.kind, ElementKind::Level(_)));
    assert!(convert(&m, &[room]).unwrap_err().contains("Only a wall"));
    let (doc, id) = freed(plain_wall);
    assert!(convert(doc.model(), &[id]).unwrap_err().contains("already"));
}
