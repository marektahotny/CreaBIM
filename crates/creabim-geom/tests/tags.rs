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

/// The first plan of `m`, and its level.
fn a_plan(m: &Model) -> (ElementId, ElementId) {
    m.iter()
        .find_map(|e| match &e.kind {
            ElementKind::View(v) => match v.kind {
                ViewKind::Plan { level, .. } => Some((e.id, level)),
                _ => None,
            },
            _ => None,
        })
        .unwrap()
}

fn drawn(m: &Model, view: ElementId, tag: ElementId) -> Option<String> {
    view_drawing(m, view)
        .unwrap()
        .items
        .iter()
        .find_map(|i| match i {
            PlanItem::Tag { id, text, .. } if *id == tag => Some(text.clone()),
            _ => None,
        })
}

/// George 2026-12-25: a tag on any element, a chimney too, describing what
/// is picked, more than one parameter if wanted.
#[test]
fn a_chimney_takes_a_tag_that_shows_what_is_picked() {
    use creabim_core::tagfield::TagField as F;
    let mut m = sample::layered_house();
    let (plan, level) = a_plan(&m);
    let c = chimney::Chimney::default();
    let part = parts::Part::chimney(
        level,
        c,
        glam::DVec2::new(2.0, 2.0),
        glam::DVec2::X,
        0.0,
        7.5,
    );
    let host = Element::new("Chimney", ElementKind::Part(part));
    let id = host.id;
    let tag = Tag::new(plan, id, glam::DVec2::new(1.0, 1.0));
    let te = Element::new("Tag", ElementKind::Tag(tag.clone()));
    let tid = te.id;
    Transaction::new("Chimney")
        .insert(host)
        .insert(te.clone())
        .apply(&mut m)
        .unwrap();
    // its usual text names no maker
    let usual = drawn(&m, plan, tid).expect("the tag is drawn");
    assert_eq!(usual, format!("Chimney\nflue Ø200\n{}", c.size()));
    // what it has is offered, what it has not is not
    let has: Vec<F> = creabim_geom::tagfields::available(&m, id)
        .into_iter()
        .map(|h| h.0)
        .collect();
    assert!(has.contains(&F::Weight) && has.contains(&F::Type) && !has.contains(&F::System));
    // the picked ones, a line each in their order
    let mut after = te.clone();
    if let ElementKind::Tag(t) = &mut after.kind {
        t.shows = vec![F::Type, F::Height, F::System, F::Weight, F::Top];
    }
    Transaction::new("Shows")
        .replace(te, after)
        .apply(&mut m)
        .unwrap();
    let kg = format!("{:.1}", c.kind().kg_m * 7.5).replace('.', ",");
    assert_eq!(
        drawn(&m, plan, tid).unwrap(),
        format!("Schiedel KERASTAR Ø200\nh. 7500\nm = {kg} kg\nH.H.=+7,500")
    );
    // its ID, once given, is offered first and alone is what a plain tag
    // reads (George 2026-12-25: "prvoradý parameter by mal byť ID prvku")
    let mut shows = vec![F::Size];
    F::Mark.toggle(&mut shows);
    assert_eq!(shows, [F::Mark, F::Size]);
    let picked = |m: &mut Model, shows: Vec<F>| {
        let te = m.get(tid).unwrap().clone();
        let mut after = te.clone();
        if let ElementKind::Tag(t) = &mut after.kind {
            t.shows = shows;
        }
        Transaction::new("Shows")
            .replace(te, after)
            .apply(m)
            .unwrap();
        drawn(m, plan, tid).unwrap()
    };
    assert_eq!(picked(&mut m, shows.clone()), c.size());
    let host = m.get(id).unwrap().clone();
    let mut named = host.clone();
    named.mark = Some("KM1".into());
    Transaction::new("Mark")
        .replace(host, named)
        .apply(&mut m)
        .unwrap();
    assert_eq!(
        creabim_geom::tagfields::available(&m, id)[0],
        (F::Mark, "KM1".to_string())
    );
    assert_eq!(picked(&mut m, vec![F::Mark]), "KM1");
    assert_eq!(picked(&mut m, shows), format!("KM1\n{}", c.size()));
    // and it is kept in the file
    let json = serde_json::to_string(m.get(tid).unwrap()).unwrap();
    let back: Element = serde_json::from_str(&json).unwrap();
    assert_eq!(&back, m.get(tid).unwrap());
}

#[test]
fn a_tag_put_on_a_pipe_is_no_penetration_label() {
    let mut m = sample::layered_house();
    let (plan, level) = a_plan(&m);
    let sys = mep::system("SV").unwrap();
    let json = serde_json::json!({
        "level": level, "system": "SV",
        "start": [1.0, 1.0, 0.3], "end": [4.0, 1.0, 0.3],
        "pipe_type": sys.pipe_type, "nominal_mm": 20.0, "outer_mm": 20.0, "inner_mm": 16.0
    });
    let pipe: mep::Pipe = serde_json::from_value(json).unwrap();
    let host = Element::new("SV 20", ElementKind::Pipe(pipe));
    let id = host.id;
    let mut t = Tag::new(plan, id, glam::DVec2::new(0.5, 0.5));
    t.end = Some(glam::DVec2::new(1.0, 0.0));
    Transaction::new("Pipe").insert(host).apply(&mut m).unwrap();
    assert!(t.labels_penetration(&m));
    t.placed = true;
    assert!(!t.labels_penetration(&m));
    let (text, _) = tag_text(&m, id);
    assert!(text.starts_with("SV 20x2"), "{text}");
    let has = creabim_geom::tagfields::available(&m, id);
    let of = |f| has.iter().find(|h| h.0 == f).map(|h| h.1.as_str());
    use creabim_core::tagfield::TagField as F;
    assert_eq!(of(F::Length), Some("len. 3000"));
    assert!(of(F::Axis).unwrap().starts_with("axis +0,300"));
}

/// Every element a sample has offers only values that say something, and
/// a wall and an opening the ones they are known by.
#[test]
fn every_element_offers_its_own_values() {
    use creabim_core::tagfield::TagField as F;
    let m = sample::furnished_house();
    for e in m.iter() {
        for (f, v) in creabim_geom::tagfields::available(&m, e.id) {
            assert!(
                !v.trim().is_empty() && !v.contains("NaN"),
                "{} {f:?}",
                e.name
            );
        }
    }
    let has = |id| {
        creabim_geom::tagfields::available(&m, id)
            .into_iter()
            .map(|h| h.0)
            .collect::<Vec<_>>()
    };
    for e in m.iter() {
        match &e.kind {
            ElementKind::Wall(_) => assert!(has(e.id).contains(&F::Thickness)),
            ElementKind::Opening(o) if o.kind == OpeningKind::Door => {
                assert!(has(e.id).contains(&F::Mark) && has(e.id).contains(&F::Size))
            }
            _ => {}
        }
    }
}

/// A wall with a build-up of its own doesn't read its type's name, which
/// says another one.
#[test]
fn a_type_overridden_by_an_own_build_up_reads_that() {
    use creabim_core::tagfield::TagField as F;
    let mut m = sample::layered_house();
    let wall = m
        .iter()
        .find(|e| {
            matches!(e.kind, ElementKind::Wall(_)) && creabim_core::assembly_of(&m, e).is_some()
        })
        .unwrap()
        .clone();
    // a type of its own, under another name than its build-up's
    let params = creabim_core::types::from_instance(&wall).unwrap();
    let of = Element::new(
        "W9",
        ElementKind::ElementType(creabim_core::types::ElementType::new(params)),
    );
    let mut typed = wall.clone();
    typed.of_type = Some(creabim_core::types::TypeRef::new(of.id));
    Transaction::new("Type")
        .insert(of)
        .replace(wall, typed.clone())
        .apply(&mut m)
        .unwrap();
    let wall = typed;
    let reads = |m: &Model| {
        creabim_geom::tagfields::available(m, wall.id)
            .into_iter()
            .find(|h| h.0 == F::Type)
            .map(|h| h.1)
    };
    assert_eq!(reads(&m).as_deref(), Some("W9"));
    let own = creabim_core::assembly_of(&m, &wall).unwrap().0.name.clone();
    let mut after = wall.clone();
    after
        .of_type
        .as_mut()
        .unwrap()
        .overrides
        .push(creabim_core::types::Param::Assembly);
    Transaction::new("Own")
        .replace(wall.clone(), after)
        .apply(&mut m)
        .unwrap();
    assert_eq!(reads(&m), Some(own));
}

/// A fence drawn since takes a tag too, with its height and length.
#[test]
fn a_fence_offers_its_height_and_length() {
    use creabim_core::tagfield::TagField as F;
    let mut m = sample::layered_house();
    let (_, level) = a_plan(&m);
    let path = creabim_core::drawpath::DrawnPath {
        points: vec![glam::DVec2::ZERO, glam::DVec2::new(10.0, 0.0)],
        ..Default::default()
    };
    let f = creabim_core::fence::Fence::new(level, path);
    let top = f.top();
    let e = Element::new("Fence", ElementKind::Fence(Box::new(f)));
    let id = e.id;
    Transaction::new("Fence").insert(e).apply(&mut m).unwrap();
    assert!(creabim_geom::annotate::centre(&m, id).is_some());
    let has = creabim_geom::tagfields::available(&m, id);
    let of = |f| has.iter().find(|h| h.0 == f).map(|h| h.1.clone());
    assert_eq!(of(F::Height), Some(format!("h. {:.0}", top * 1000.0)));
    assert_eq!(of(F::Length).as_deref(), Some("len. 10000"));
}
