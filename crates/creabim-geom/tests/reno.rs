//! Renovation stages on a plan: what each stage draws and in what colour.
use creabim_core::reno::{self, Reno, RenoView};
use creabim_core::*;
use creabim_geom::plan::PlanItem;
use creabim_geom::section::view_drawing;

/// The sample house with one wall demolished, the rest (and every door
/// and window) existing but one door, which is new: its plan view shows
/// stage `stage`.
fn house(stage: Option<RenoView>) -> (Model, ElementId, ElementId, ElementId) {
    let mut m = sample::sample_house();
    let view = m
        .iter()
        .find(
            |e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. })),
        )
        .unwrap()
        .id;
    let door = m
        .iter()
        .find(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door))
        .unwrap()
        .clone();
    let ElementKind::Opening(o) = &door.kind else {
        unreachable!()
    };
    let drawn = view_drawing(&m, view).unwrap();
    let gone = m
        .iter()
        .find(|e| {
            matches!(e.kind, ElementKind::Wall(_))
                && e.id != o.host
                && drawn.items.iter().any(|i| i.id() == e.id)
        })
        .map(|e| e.id)
        .unwrap();
    let mut tx = Transaction::new("Renovation");
    for e in m.iter() {
        if !reno::has_state(&e.kind) {
            continue;
        }
        let mut now = e.clone();
        now.reno = Some(if e.id == gone {
            Reno::Demolished
        } else if e.id == door.id {
            Reno::New
        } else {
            Reno::Existing
        });
        tx = tx.replace(e.clone(), now);
    }
    let v = m.get(view).unwrap().clone();
    let mut staged = v.clone();
    if let ElementKind::View(sv) = &mut staged.kind {
        sv.reno = stage;
    }
    tx = tx.replace(v, staged);
    tx.apply(&mut m).unwrap();
    (m, view, gone, door.id)
}

fn tints(m: &Model, view: ElementId, id: ElementId) -> Vec<[f32; 3]> {
    view_drawing(m, view)
        .unwrap()
        .items
        .iter()
        .filter_map(|i| match i {
            PlanItem::Tint { id: t, rgb, .. } if *t == id => Some(*rgb),
            _ => None,
        })
        .collect()
}

fn shown(m: &Model, view: ElementId, id: ElementId) -> bool {
    view_drawing(m, view)
        .unwrap()
        .items
        .iter()
        .any(|i| i.id() == id)
}

#[test]
fn each_stage_draws_its_part_of_the_work() {
    // no stage: everything as usual, no colours
    let (m, v, gone, door) = house(None);
    assert!(shown(&m, v, gone) && shown(&m, v, door));
    assert!(tints(&m, v, gone).is_empty());

    // existing: the demolished wall plain, the new door not there
    let (m, v, gone, door) = house(Some(RenoView::Existing));
    assert!(shown(&m, v, gone) && !shown(&m, v, door));
    assert!(tints(&m, v, gone).is_empty());

    // demolition: the wall yellow, the new door's hole yellow too
    let (m, v, gone, door) = house(Some(RenoView::Demolition));
    assert!(tints(&m, v, gone).contains(&reno::DEMOLISHED));
    assert!(tints(&m, v, door).contains(&reno::DEMOLISHED));

    // new: the wall gone, the door in red
    let (m, v, gone, door) = house(Some(RenoView::New));
    assert!(!shown(&m, v, gone) && shown(&m, v, door));
    // (its hole in the existing wall, frame and leaf washed red)
    let t = tints(&m, v, door);
    assert!(!t.is_empty() && t.iter().all(|c| *c == reno::NEW));
}

#[test]
fn a_window_keeps_its_mark_in_every_stage() {
    let (m, ..) = house(None);
    let marks = |stage: Option<RenoView>| {
        let staged = match stage {
            Some(s) => reno::staged(&m, s),
            None => m.clone(),
        };
        m.iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(_)))
            .filter_map(|e| Some((e.id, marks::mark_of(&staged, e.id)?)))
            .collect::<std::collections::HashMap<_, _>>()
    };
    let all = marks(None);
    for s in RenoView::ALL {
        for (id, m) in marks(Some(s)) {
            assert_eq!(all.get(&id), Some(&m), "{s:?}");
        }
    }
}

/// Coloured linework of element `id`: its curves' colours.
fn curves(m: &Model, view: ElementId, id: ElementId) -> Vec<[f32; 3]> {
    view_drawing(m, view)
        .unwrap()
        .items
        .iter()
        .filter_map(|i| match i {
            PlanItem::Curve { id: t, rgb, .. } if *t == id => Some(*rgb),
            _ => None,
        })
        .collect()
}

#[test]
fn a_demolished_door_is_drawn_yellow() {
    // George 2026-12-09: a door set to Búrané stayed black in "Všetko"
    let (mut m, v, _, _) = house(Some(RenoView::All));
    let door = m
        .iter()
        .find(|e| {
            matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door)
                && e.reno == Some(Reno::Existing)
        })
        .cloned()
        .expect("an existing door");
    let mut gone = door.clone();
    gone.reno = Some(Reno::Demolished);
    Transaction::new("Demolish")
        .replace(door.clone(), gone)
        .apply(&mut m)
        .unwrap();
    for stage in [RenoView::All, RenoView::Demolition, RenoView::Existing] {
        let mut m = m.clone();
        let view = m.get(v).unwrap().clone();
        let mut staged = view.clone();
        if let ElementKind::View(sv) = &mut staged.kind {
            sv.reno = Some(stage);
        }
        Transaction::new("Stage")
            .replace(view, staged)
            .apply(&mut m)
            .unwrap();
        let c = curves(&m, v, door.id);
        if stage == RenoView::Existing {
            // existing state: plain
            assert!(c.is_empty());
            continue;
        }
        assert!(!c.is_empty(), "{stage:?}");
        assert!(c.iter().all(|c| *c == reno::DEMOLISHED), "{stage:?}");
        assert!(
            tints(&m, v, door.id).contains(&reno::DEMOLISHED),
            "{stage:?}"
        );
    }
}

#[test]
fn a_new_door_is_drawn_red_in_the_new_state() {
    let (m, v, _, door) = house(Some(RenoView::New));
    let c = curves(&m, v, door);
    assert!(!c.is_empty() && c.iter().all(|c| *c == reno::NEW));
    let (m, v, _, door) = house(Some(RenoView::Existing));
    assert!(curves(&m, v, door).is_empty());
}

/// The sample house, all existing, with one existing door taken down; its
/// plan shows `stage`. Gives the model, the view, the door and its wall.
fn walled_up(stage: RenoView) -> (Model, ElementId, ElementId, ElementId) {
    let (mut m, v, gone_wall, _) = house(Some(stage));
    let door = m
        .iter()
        .find(|e| {
            matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door
                && o.host != gone_wall)
                && e.reno == Some(Reno::Existing)
        })
        .cloned()
        .expect("an existing door");
    let ElementKind::Opening(o) = &door.kind else {
        unreachable!()
    };
    let wall = o.host;
    let mut gone = door.clone();
    gone.reno = Some(Reno::Demolished);
    Transaction::new("Demolish")
        .replace(door.clone(), gone)
        .apply(&mut m)
        .unwrap();
    (m, v, door.id, wall)
}

#[test]
fn a_door_taken_down_is_walled_up_red_in_the_new_state() {
    // George 2026-12-14: "v novom stave sa musí objaviť červeným to, že sa
    // to miesto domurovalo, čiže materiál steny, len červeným"
    let (m, v, door, wall) = walled_up(RenoView::New);
    let ElementKind::Opening(o) = &m.get(door).unwrap().kind else {
        unreachable!()
    };
    let ElementKind::Wall(w) = &m.get(wall).unwrap().kind else {
        unreachable!()
    };
    // the door is gone, the wall whole with its hatch through the place
    assert!(!shown(&m, v, door));
    let mid = w.start + w.direction() * (o.offset + o.width / 2.0);
    let d = view_drawing(&m, v).unwrap();
    let red = d.items.iter().any(|i| match i {
        PlanItem::Tint { id, points, rgb } if *id == wall && *rgb == reno::NEW => {
            let (lo, hi) = points.iter().fold(
                (glam::DVec2::splat(f64::MAX), glam::DVec2::splat(f64::MIN)),
                |(lo, hi), p| (lo.min(*p), hi.max(*p)),
            );
            mid.cmpge(lo - 1e-6).all() && mid.cmple(hi + 1e-6).all()
        }
        _ => false,
    });
    assert!(red, "the walled-up place is red");
    // with its joints to the old wall in red
    assert!(curves(&m, v, wall).contains(&reno::NEW));
    // not in the other stages
    for stage in [RenoView::Existing, RenoView::Demolition, RenoView::All] {
        let (m, v, _, wall) = walled_up(stage);
        assert!(curves(&m, v, wall).is_empty(), "{stage:?}");
    }
}

#[test]
fn a_new_door_in_the_place_of_an_old_one_is_not_walled_up() {
    let (mut m, v, door, wall) = walled_up(RenoView::New);
    // the same door put in again, new
    let mut again = m.get(door).unwrap().clone();
    again.id = ElementId::new();
    again.reno = Some(Reno::New);
    again.mark = None;
    Transaction::new("Again")
        .insert(again)
        .apply(&mut m)
        .unwrap();
    assert!(creabim_geom::infill::infills(&m).is_empty());
    assert!(curves(&m, v, wall).is_empty());
}

#[test]
fn a_walled_up_door_is_red_in_a_section_and_an_elevation_too() {
    let (mut m, _, door, wall) = walled_up(RenoView::New);
    let ElementKind::Opening(o) = &m.get(door).unwrap().kind else {
        unreachable!()
    };
    let ElementKind::Wall(w) = &m.get(wall).unwrap().kind else {
        unreachable!()
    };
    let (d, n) = (w.direction(), w.direction().perp());
    let mid = w.start + d * (o.offset + o.width / 2.0);
    let t = w.thickness;
    // a section across the wall through the place, and an elevation
    // 0.3 m in front of its face looking at it
    let mut views = vec![];
    for (a, b, cut) in [
        (mid - n * 1.0 + d * 0.0, mid + n * 1.0, true),
        (
            mid + n * (t / 2.0 + 0.3) + d * 1.5,
            mid + n * (t / 2.0 + 0.3) - d * 1.5,
            false,
        ),
    ] {
        // the viewer looks to the left of the line: turn it so it looks at
        // the place
        let (a, b) = if (b - a).perp().dot(mid - a) < 0.0 {
            (b, a)
        } else {
            (a, b)
        };
        let mut v = View::section(a, b, 2.0, cut);
        v.reno = Some(RenoView::New);
        let e = Element::new("S", ElementKind::View(v));
        views.push(e.id);
        Transaction::new("Section").insert(e).apply(&mut m).unwrap();
    }
    for v in views {
        assert!(
            tints(&m, v, wall).contains(&reno::NEW),
            "{:?}",
            m.get(v).map(|e| &e.kind)
        );
    }
}

#[test]
fn the_take_off_lists_demolition_walling_up_and_new_works_apart() {
    // George 2026-12-14: "do výkazov... aj búracie práce aj domurovávanie,
    // nové práce"
    use creabim_core::takeoff::Layout;
    let (m, _, door, wall) = walled_up(RenoView::New);
    let ElementKind::Opening(o) = &m.get(door).unwrap().kind else {
        unreachable!()
    };
    let ElementKind::Wall(w) = &m.get(wall).unwrap().kind else {
        unreachable!()
    };
    let lines = creabim_geom::takeoff::lines(&m);
    let works = |l: &creabim_core::takeoff::Line| reno::works(&m, l.element, l.category);
    // what stands and stays is no work
    assert!(lines.iter().all(|l| works(l) != reno::Works::Existing));
    // the door taken down walled up in the wall's own layers, all of it
    let up: Vec<_> = lines
        .iter()
        .filter(|l| l.category == reno::WALLED_UP && l.element == door)
        .collect();
    assert!(!up.is_empty());
    let t: f64 = up.iter().map(|l| l.thickness).sum();
    assert!((t - w.thickness).abs() < 1e-6, "{t} vs {}", w.thickness);
    for l in &up {
        assert!((l.quantity.area - o.width * o.height).abs() < 1e-6);
        assert!((l.quantity.volume - o.width * o.height * l.thickness).abs() < 1e-6);
    }
    // the new door's hole in the existing wall is demolition; the
    // demolished wall too; the new door new work
    let of = |want: Reno, wall: bool| {
        m.iter()
            .find(|e| {
                e.reno == Some(want)
                    && if wall {
                        matches!(e.kind, ElementKind::Wall(_))
                    } else {
                        matches!(e.kind, ElementKind::Opening(_))
                    }
            })
            .unwrap()
            .id
    };
    let (gone, new_door) = (of(Reno::Demolished, true), of(Reno::New, false));
    assert!(lines
        .iter()
        .any(|l| l.category == reno::OPENINGS_CUT && l.element == new_door));
    assert!(lines
        .iter()
        .any(|l| l.element == gone && works(l) == reno::Works::Demolition));
    assert!(lines
        .iter()
        .any(|l| l.element == new_door && works(l) == reno::Works::New));
    // the table: the works as its outer groups, in their order
    let t = creabim_geom::takeoff::table_measured(&m, &Layout::default(), false);
    let top: Vec<String> = t
        .schedule
        .rows
        .iter()
        .zip(&t.depth)
        .filter(|(r, d)| r.group && **d == 0)
        .map(|(r, _)| r.cells[0].trim().to_string())
        .collect();
    assert_eq!(
        top,
        ["Demolition works", "Walling up of openings", "New works"],
        "{top:?}"
    );
}

#[test]
fn a_take_off_without_a_renovation_is_as_it_was() {
    let m = sample::sample_house();
    let lines = creabim_geom::takeoff::lines(&m);
    assert!(lines
        .iter()
        .all(|l| l.category != reno::WALLED_UP && l.category != reno::OPENINGS_CUT));
    let t = creabim_geom::takeoff::table_measured(&m, &Default::default(), false);
    assert!(!t.schedule.rows.iter().any(|r| r.cells[0].contains("works")));
}
