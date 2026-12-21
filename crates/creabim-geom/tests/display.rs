//! Elements drawn as they are set to be, by state and by drawing
//! (George 2026-12-21).

use creabim_core::display::{set_rule, set_view_rule, Display, LineState, StateFill, StateLook};
use creabim_core::drawingkinds::DrawingKind;
use creabim_core::styles::{LinePattern, Rgb, Target, Weight};
use creabim_core::*;
use creabim_geom::looks::{item_state, Looks};
use creabim_geom::plan::{Pen, PlanItem};
use creabim_geom::section::view_drawing;

const RED: Rgb = Rgb([1.0, 0.0, 0.0]);

fn edit(m: &mut Model, id: ElementId, f: impl FnOnce(&mut Element)) {
    let before = m.get(id).unwrap().clone();
    let mut e = before.clone();
    f(&mut e);
    Transaction::new("Edit")
        .replace(before, e)
        .apply(m)
        .unwrap();
}

fn add(m: &mut Model, e: Element) {
    Transaction::new("Add").insert(e).apply(m).unwrap();
}

fn view(m: &mut Model, v: View) -> ElementId {
    let e = Element::new("View", ElementKind::View(v));
    let id = e.id;
    add(m, e);
    id
}

fn plan(m: &mut Model) -> ElementId {
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.abs().total_cmp(&b.1.elevation.abs()))
        .unwrap()
        .0
        .id;
    view(m, View::plan(level))
}

fn of(m: &Model, v: ElementId, id: ElementId) -> Vec<PlanItem> {
    let mut items = view_drawing(m, v).unwrap().items;
    items.retain(|it| it.id() == id);
    items
}

fn first_wall(m: &Model, v: ElementId) -> ElementId {
    let items = view_drawing(m, v).unwrap().items;
    items
        .iter()
        .find(|it| {
            matches!(it, PlanItem::Fill { .. })
                && matches!(m.get(it.id()).unwrap().kind, ElementKind::Wall(_))
        })
        .unwrap()
        .id()
}

fn show() -> Display {
    Display {
        shown: Some(true),
        ..Display::default()
    }
}

#[test]
fn one_wall_shows_though_the_walls_are_off() {
    let mut m = sample::sample_house();
    let v = plan(&mut m);
    let wall = first_wall(&m, v);
    edit(&mut m, v, |e| {
        if let ElementKind::View(v) = &mut e.kind {
            v.hidden.set_category(Category::Walls, true);
        }
    });
    assert!(of(&m, v, wall).is_empty());
    edit(&mut m, wall, |e| {
        set_rule(&mut e.display, Some(DrawingKind::Plan), show())
    });
    assert!(!of(&m, v, wall).is_empty());
    let others = view_drawing(&m, v).unwrap().items;
    assert!(others.iter().all(|it| it.id() == wall
        || !matches!(m.get(it.id()).map(|e| &e.kind), Some(ElementKind::Wall(_)))));
    // hidden in every drawing of the kind, though the walls are on
    edit(&mut m, v, |e| {
        if let ElementKind::View(v) = &mut e.kind {
            v.hidden.set_category(Category::Walls, false);
        }
    });
    edit(&mut m, wall, |e| {
        let hide = Display {
            shown: Some(false),
            ..Display::default()
        };
        set_rule(&mut e.display, Some(DrawingKind::Plan), hide)
    });
    assert!(of(&m, v, wall).is_empty());
}

#[test]
fn what_the_drawing_has_no_lines_for_shows_its_real_outline() {
    let mut m = sample::sample_house();
    let v = plan(&mut m);
    let Some(ElementKind::View(View {
        kind: ViewKind::Plan { level: own, .. },
        ..
    })) = m.get(v).map(|e| e.kind.clone())
    else {
        panic!()
    };
    let level = m.levels().find(|l| l.0.id != own).unwrap().0.id;
    // a slab well over the cut, on no storey of the plan's range
    let boundary = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (0.0, 1.0)]
        .map(|(x, y)| glam::DVec2::new(x, y))
        .to_vec();
    let mut slab = Slab::new(level, boundary, 0.2);
    slab.top_offset = 40.0;
    let slab = Element::new("Slab", ElementKind::Slab(slab));
    let id = slab.id;
    add(&mut m, slab);
    assert!(of(&m, v, id).is_empty());
    // everywhere means every storey it passes through, and it passes none
    edit(&mut m, id, |e| set_rule(&mut e.display, None, show()));
    assert!(of(&m, v, id).is_empty());
    // asked for in this view it is drawn: over the cut, dash and two dots
    edit(&mut m, v, |e| {
        if let ElementKind::View(v) = &mut e.kind {
            set_view_rule(v, Target::Element(id), show());
        }
    });
    let items = of(&m, v, id);
    assert!(!items.is_empty());
    assert!(items
        .iter()
        .all(|it| item_state(it) == Some(LineState::Above)));
}

#[test]
fn a_state_takes_its_own_line_or_none() {
    let mut m = sample::sample_house();
    let v = plan(&mut m);
    let wall = first_wall(&m, v);
    let look = |m: &Model| {
        let Some(ElementKind::View(x)) = m.get(v).map(|e| &e.kind) else {
            panic!()
        };
        Looks::for_view(m, v, x)
    };
    let before = look(&m).stroke(wall, Pen::Cut);
    let seen = look(&m).stroke(wall, Pen::Projection);
    let own = Display {
        cut: StateLook {
            weight: Some(Weight::Mm(0.77)),
            pattern: Some(LinePattern::Dashed),
            colour: Some(RED),
            ..StateLook::default()
        },
        ..Display::default()
    };
    edit(&mut m, wall, |e| {
        set_rule(&mut e.display, None, own.clone())
    });
    let (s, rgb, _) = look(&m).stroke(wall, Pen::Cut);
    assert_ne!(before.0.width, 0.77);
    assert_eq!(
        (s.width, s.dash, rgb),
        (0.77, Some([2.0, 1.0]), Some(RED.0))
    );
    // the other states as they were
    assert_eq!(look(&m).stroke(wall, Pen::Projection), seen);
    // not drawn when cut: neither its lines nor its hatch
    edit(&mut m, wall, |e| {
        let mut l = own.clone();
        l.cut.draw = Some(false);
        set_rule(&mut e.display, None, l);
    });
    assert!(of(&m, v, wall)
        .iter()
        .all(|it| item_state(it) != Some(LineState::Cut)));
}

#[test]
fn what_is_seen_takes_its_own_fill() {
    let mut m = sample::sample_house();
    let (a, b) = (glam::DVec2::new(-20.0, -5.0), glam::DVec2::new(30.0, -5.0));
    let v = view(&mut m, View::section(a, b, 60.0, false));
    let wall = view_drawing(&m, v)
        .unwrap()
        .items
        .iter()
        .find(|it| matches!(m.get(it.id()).map(|e| &e.kind), Some(ElementKind::Wall(_))))
        .unwrap()
        .id();
    let shades = |m: &Model| {
        of(m, v, wall)
            .into_iter()
            .filter(|it| matches!(it, PlanItem::Shade { rgb, .. } if *rgb == RED.0))
            .count()
    };
    assert_eq!(shades(&m), 0);
    edit(&mut m, wall, |e| {
        let mut l = Display::default();
        l.visible.fill = Some(StateFill::Colour(RED));
        set_rule(&mut e.display, Some(DrawingKind::Section), l);
    });
    assert!(shades(&m) > 0);
}
