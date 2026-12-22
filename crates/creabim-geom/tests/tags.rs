use creabim_core::*;
use creabim_geom::annotate::{centre, tag_text};
use creabim_geom::section::view_drawing;
use creabim_geom::PlanItem;

/// The roof, columns, beams, stairs and railings of a model.
fn members(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| members::is_member(&e.kind))
        .map(|e| e.id)
        .collect()
}

#[test]
fn roofs_and_other_members_have_a_place_and_a_text_for_their_tags() {
    let m = sample::layered_house();
    let ids = members(&m);
    assert!(ids
        .iter()
        .any(|id| matches!(m.get(*id).unwrap().kind, ElementKind::Roof(_))));
    for id in ids {
        assert!(centre(&m, id).is_some(), "{}", m.get(id).unwrap().name);
        assert!(!tag_text(&m, id).0.is_empty());
    }
}

#[test]
fn furniture_and_fixtures_are_tagged_with_their_type_marks() {
    let mut m = sample::furnished_house();
    let marks = marks::object_marks(&m);
    let of = |name: &str| {
        m.iter()
            .find(|e| e.name.starts_with(name) && matches!(e.kind, ElementKind::Object(_)))
            .unwrap_or_else(|| panic!("a {name}"))
            .id
    };
    let (socket, light, sofa) = (
        of("Double socket"),
        of("Ceiling light, pendant"),
        of("Sofa"),
    );
    // a type's objects share its mark, its category's letter first
    let (text, round) = tag_text(&m, socket);
    assert!(text.starts_with('E') && round, "{text}");
    assert!(tag_text(&m, light).0.starts_with('L'));
    assert!(tag_text(&m, sofa).0.starts_with('F'));
    let mut seen: Vec<&String> = marks.values().collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), marks.len(), "marks are unique");
    // the tag sits at the light's middle, under the ceiling
    let c = centre(&m, light).unwrap();
    assert!(c.z > 2.0 && c.z < 2.75, "{c}");
    let plan = m
        .iter()
        .find(
            |e| matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { .. })),
        )
        .unwrap()
        .id;
    let tag = Element::new(
        "Tag",
        ElementKind::Tag(Tag::new(plan, socket, glam::DVec2::new(0.5, 0.5))),
    );
    let id = tag.id;
    Transaction::new("Tag the socket")
        .insert(tag)
        .apply(&mut m)
        .unwrap();
    let d = view_drawing(&m, plan).unwrap();
    assert!(d
        .items
        .iter()
        .any(|i| matches!(i, PlanItem::Tag { id: t, text: s, .. } if *t == id && *s == text)));
}

#[test]
fn a_tag_on_the_roof_shows_in_a_section() {
    let mut m = sample::layered_house();
    let roof = m
        .iter()
        .find(|e| matches!(e.kind, ElementKind::Roof(_)))
        .unwrap()
        .id;
    let section = m
        .iter()
        .find(|e| {
            matches!(&e.kind, ElementKind::View(v) if matches!(v.kind, ViewKind::Section { cut: true, .. }))
        })
        .unwrap()
        .id;
    let tag = Element::new(
        "Tag",
        ElementKind::Tag(Tag::new(section, roof, glam::DVec2::new(1.0, 1.0))),
    );
    let id = tag.id;
    Transaction::new("Tag the roof")
        .insert(tag)
        .apply(&mut m)
        .unwrap();
    let d = view_drawing(&m, section).unwrap();
    let text = tag_text(&m, roof).0;
    assert!(text.contains('°'), "{text}");
    assert!(d
        .items
        .iter()
        .any(|i| matches!(i, PlanItem::Tag { id: t, .. } if *t == id)));
}

#[test]
fn a_radiator_reads_its_kind_size_and_valves() {
    use creabim_core::catalogue::towels::TowelRail;
    use creabim_core::mep::{Pipe, Valve};
    let mut doc = Document::from_model(sample::sample_house());
    let level = doc.model().levels().next().unwrap().0.id;
    let rail = TowelRail {
        height: 1220,
        length: 500,
        range: 0,
    };
    let (tx, type_id) = objects::add_to_model(doc.model(), &rail.object());
    doc.commit(tx).unwrap();
    let r = objects::instance(type_id, "Rebrík", level, glam::DVec2::new(2.0, 2.0), 0.0);
    let rid = r.id;
    let pipe = |x: f64| {
        Element::new(
            "UK",
            ElementKind::Pipe(Pipe {
                level,
                system: "UKP".into(),
                start: glam::DVec3::new(x, 1.0, 0.1),
                end: glam::DVec3::new(x, 2.0, 0.1),
                pipe_type: "HERZ".into(),
                nominal_mm: 16.0,
                outer_mm: 16.0,
                inner_mm: 12.0,
                height_mm: None,
                insulation_mm: 0.0,
                insulation_set: false,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        )
    };
    let (a, b) = (pipe(1.8), pipe(2.2));
    let mut trv = Valve::new(a.id, 0.9, "termostaticky");
    trv.preset = Some("1".into());
    let mut rv = Valve::new(b.id, 0.9, "spiatocka");
    rv.preset = Some("10".into());
    let tx = Transaction::new("rad")
        .insert(r)
        .insert(a)
        .insert(b)
        .insert(Element::new("TRV", ElementKind::Valve(trv)))
        .insert(Element::new("RV", ElementKind::Valve(rv)));
    doc.commit(tx).unwrap();
    let (text, _) = tag_text(doc.model(), rid);
    // the office's sample (George 2026-11-29): the type code, then each
    // valve's type/DN/presetting, wide open written without one, the
    // valves side by side (George 2026-11-30)
    assert_eq!(text, "KLCM/122/50\nTS-90-V/10/1,0  RL-5/10", "{text}");
    // the legend explains them
    let legend = creabim_geom::serviceslegend::equipment(doc.model(), None);
    assert!(legend.iter().any(|r| r.0 == "KLCM/122/50"), "{legend:?}");
    assert!(legend
        .iter()
        .any(|r| r.1.contains("šírka vykurovacieho telesa (cm)")));
    assert!(legend.iter().any(|r| r.0.starts_with("TS-90-V/10")));
}
