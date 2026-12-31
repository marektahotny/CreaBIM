//! An element redrawn by hand in one view (George 2026-12-21).

use creabim_core::sample::sample_house;
use creabim_core::{
    DetailItem, DetailKind, Document, Element, ElementId, ElementKind, Op, Transaction, View,
    ViewKind,
};
use creabim_geom::plan::PlanItem;
use creabim_geom::redraw;
use creabim_geom::section::{cut_fills, view_drawing};
use glam::DVec2;

fn views(doc: &Document) -> [ElementId; 3] {
    let find = |f: &dyn Fn(&View) -> bool| {
        doc.model()
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::View(v) if f(v)))
            .map(|e| e.id)
            .unwrap()
    };
    [
        find(&|v| matches!(v.kind, ViewKind::Plan { .. })),
        find(&|v| matches!(v.kind, ViewKind::Section { cut: true, .. })),
        find(&|v| matches!(v.kind, ViewKind::Section { cut: false, .. })),
    ]
}

fn items_of(doc: &Document, view: ElementId, id: ElementId) -> Vec<PlanItem> {
    let d = view_drawing(doc.model(), view).unwrap();
    d.items.into_iter().filter(|i| i.id() == id).collect()
}

/// The wall `view` draws most of.
fn wall_in(doc: &Document, view: ElementId) -> ElementId {
    let walls = doc.model().iter();
    let walls = walls.filter(|e| matches!(e.kind, ElementKind::Wall(_)));
    walls
        .max_by_key(|e| items_of(doc, view, e.id).len())
        .unwrap()
        .id
}

fn redraw(doc: &mut Document, view: ElementId, id: ElementId) -> Vec<ElementId> {
    let mut tx = Transaction::new("Redraw");
    let mut ids = vec![];
    for d in redraw::pieces(doc.model(), view, id).unwrap() {
        let e = Element::new("Line", ElementKind::Detail(d));
        ids.push(e.id);
        tx = tx.insert(e);
    }
    doc.commit(tx).unwrap();
    ids
}

fn lined(items: &[PlanItem]) -> f64 {
    items
        .iter()
        .map(|i| match i {
            PlanItem::Line { a, b, .. } => a.distance(*b),
            _ => 0.0,
        })
        .sum()
}

#[test]
fn redrawn_in_one_view_the_model_and_other_views_stay() {
    for n in 0..3 {
        let mut doc = Document::from_model(sample_house());
        let all = views(&doc);
        let view = all[n];
        let wall = wall_in(&doc, view);
        let before: Vec<_> = all
            .iter()
            .map(|v| view_drawing(doc.model(), *v).unwrap())
            .collect();
        let own = items_of(&doc, view, wall);
        assert!(!own.is_empty());
        let pieces = redraw(&mut doc, view, wall);
        assert_eq!(
            redraw::pieces_of(doc.model(), view, wall).len(),
            pieces.len()
        );
        // none of its own lines there, as much drawn by the pieces
        assert_eq!(lined(&items_of(&doc, view, wall)), 0.0, "view {n}");
        let drawn: Vec<PlanItem> = pieces
            .iter()
            .flat_map(|p| items_of(&doc, view, *p))
            .collect();
        let (a, b) = (lined(&own), lined(&drawn));
        assert!(b > 0.0 && b <= a + 1e-6, "view {n}: {a} {b}");
        for (m, v) in all.iter().enumerate().filter(|(m, _)| *m != n) {
            assert_eq!(
                view_drawing(doc.model(), *v).unwrap().items,
                before[m].items
            );
        }
        assert!(redraw::outdated(doc.model()).is_empty(), "view {n}");
        // the last piece gone, its own lines are back
        let mut tx = Transaction::new("Original lines");
        for p in &pieces {
            tx.ops
                .push(Op::Remove(doc.model().get(*p).unwrap().clone()));
        }
        doc.commit(tx).unwrap();
        assert_eq!(
            view_drawing(doc.model(), view).unwrap().items,
            before[n].items
        );
        // and one undo brings the drawing by hand again
        assert!(doc.undo());
        assert_eq!(lined(&items_of(&doc, view, wall)), 0.0);
        assert!(doc.undo());
        assert_eq!(
            view_drawing(doc.model(), view).unwrap().items,
            before[n].items
        );
    }
}

#[test]
fn a_cut_redrawn_keeps_its_place_and_its_material_in_the_legend() {
    let mut doc = Document::from_model(sample_house());
    let [_, section, _] = views(&doc);
    let wall = wall_in(&doc, section);
    let fills = |doc: &Document| {
        let mut f: Vec<_> = cut_fills(doc.model(), section)
            .iter()
            .filter(|f| f.0 == wall)
            .map(|f| format!("{:?}", f.1))
            .collect();
        f.sort();
        f
    };
    let before = fills(&doc);
    assert!(!before.is_empty());
    redraw(&mut doc, section, wall);
    assert_eq!(fills(&doc), before);
}

#[test]
fn lines_already_drawn_take_the_elements_place_and_go_with_it() {
    let mut doc = Document::from_model(sample_house());
    let [plan, ..] = views(&doc);
    let wall = wall_in(&doc, plan);
    let mut line = DetailItem::new(
        plan,
        DetailKind::Line(Default::default()),
        vec![DVec2::ZERO, DVec2::X],
    );
    line.of = Some(redraw::mark(doc.model(), plan, wall));
    let e = Element::new("Line", ElementKind::Detail(line));
    let id = e.id;
    doc.commit(Transaction::new("Line").insert(e)).unwrap();
    assert_eq!(lined(&items_of(&doc, plan, wall)), 0.0);
    assert!((lined(&items_of(&doc, plan, id)) - 1.0).abs() < 1e-9);
    // the element hidden, its drawing is hidden too
    doc.edit(plan, "Hide", |e| {
        if let ElementKind::View(v) = &mut e.kind {
            v.hidden.set_element(wall, true);
        }
    })
    .unwrap();
    assert!(items_of(&doc, plan, id).is_empty());
    assert!(redraw::outdated(doc.model()).is_empty());
    assert!(doc.undo());
    // the drawing hidden, its own lines are back: nothing goes missing
    doc.edit(plan, "Hide", |e| {
        if let ElementKind::View(v) = &mut e.kind {
            v.hidden.set_element(id, true);
        }
    })
    .unwrap();
    assert!(lined(&items_of(&doc, plan, wall)) > 1.0);
    assert!(doc.undo());
    // the model moved on: said, not followed
    assert!(redraw::outdated(doc.model()).is_empty());
    doc.edit(wall, "Thicker", |e| {
        if let ElementKind::Wall(w) = &mut e.kind {
            w.assembly = None;
            w.thickness += 0.1;
        }
    })
    .unwrap();
    assert_eq!(redraw::outdated(doc.model()), vec![(wall, plan)]);
    // deleted with its element
    let tx = Transaction::new("Delete").remove_cascade(doc.model(), wall);
    doc.commit(tx).unwrap();
    assert!(doc.model().get(id).is_none());
}

#[test]
fn drafting_of_old_projects_reads_and_writes_as_before() {
    let line = DetailItem::new(
        ElementId::new(),
        DetailKind::Line(Default::default()),
        vec![DVec2::ZERO, DVec2::X],
    );
    let json = serde_json::to_string(&line).unwrap();
    assert!(!json.contains("\"of\""), "{json}");
    let back: DetailItem = serde_json::from_str(&json).unwrap();
    assert_eq!(back, line);
}

#[test]
fn what_covers_what_stays_as_it_was() {
    let mut doc = Document::from_model(sample_house());
    for view in views(&doc) {
        let wall = wall_in(&doc, view);
        // whose fills are laid over whose, in the order drawn
        let order = |doc: &Document| -> Vec<ElementId> {
            let d = view_drawing(doc.model(), view).unwrap();
            let mut ids: Vec<ElementId> = d
                .items
                .iter()
                .filter(|i| matches!(i, PlanItem::Fill { .. } | PlanItem::Shade { .. }))
                .map(|i| redraw::redraws(doc.model(), i.id()).unwrap_or(i.id()))
                .collect();
            ids.dedup();
            ids
        };
        let before = order(&doc);
        redraw(&mut doc, view, wall);
        assert_eq!(order(&doc), before);
        assert!(doc.undo());
    }
}

#[test]
fn the_drawing_by_hand_goes_to_dxf_in_the_elements_place() {
    use creabim_geom::dxfout::{view_dxf, DxfVersion};
    let mut doc = Document::from_model(sample_house());
    let [plan, ..] = views(&doc);
    let wall = wall_in(&doc, plan);
    let dxf = |doc: &Document| {
        let m = doc.model();
        let Some(ElementKind::View(v)) = m.get(plan).map(|e| &e.kind) else {
            unreachable!()
        };
        let d = view_drawing(m, plan).unwrap();
        let looks = creabim_geom::looks::Looks::for_view(m, plan, v);
        view_dxf(m, &d, &looks, v.scale, DxfVersion::R2018)
    };
    // a line nothing else in the plan draws, 12.345 m long
    let mut line = DetailItem::new(
        plan,
        DetailKind::Line(Default::default()),
        vec![DVec2::new(-1.0, -7.0), DVec2::new(11.345, -7.0)],
    );
    line.of = Some(redraw::mark(doc.model(), plan, wall));
    let before = dxf(&doc);
    doc.commit(Transaction::new("Line").insert(Element::new("Line", ElementKind::Detail(line))))
        .unwrap();
    let after = dxf(&doc);
    assert!(!before.contains("11345") && after.contains("11345"));
    assert!(after.len() < before.len(), "the wall's own lines are out");
}
