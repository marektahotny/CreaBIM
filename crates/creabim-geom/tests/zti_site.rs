//! The plumbing's site plan made from the architect's, and its legend
//! (George 2026-12-30).

use creabim_core::utility::{NetKind, NetState, UtilityLine};
use creabim_core::{
    Dimension, Document, Element, ElementId, ElementKind, HostPoint, Model, Note, Sketch,
    Transaction, Workplane,
};
use creabim_geom::docset::{site_plan_sheet, view_part, zti_site_sheet};
use creabim_geom::plan::PlanItem;
use creabim_geom::ztisite::{self, Group};
use glam::DVec2;

fn add(doc: &mut Document, name: &str, k: ElementKind) -> ElementId {
    let e = Element::new(name, k);
    let id = e.id;
    doc.commit(Transaction::new("t").insert(e)).unwrap();
    id
}

fn net(doc: &mut Document, site: ElementId, n: (NetKind, NetState, &str), pts: [(f64, f64); 2]) {
    let mut sk = Sketch::polyline(
        None,
        Workplane::ground(0.0),
        pts.iter().map(|p| DVec2::new(p.0, p.1)).collect(),
        false,
    );
    sk.view = Some(site);
    sk.net = Some(UtilityLine {
        kind: n.0,
        state: n.1,
        note: n.2.into(),
        depth: None,
    });
    add(doc, "Net", ElementKind::Sketch(sk));
}

fn note(view: ElementId) -> Note {
    serde_json::from_value(serde_json::json!({
        "view": view, "at": [3.0, -14.0], "text": "ZELENÝ PÁS"
    }))
    .unwrap()
}

fn find(m: &Model, pick: impl Fn(&creabim_core::View) -> bool) -> Vec<ElementId> {
    m.iter()
        .filter(|e| matches!(&e.kind, ElementKind::View(v) if pick(v)))
        .map(|e| e.id)
        .collect()
}

fn legend(m: &Model) -> Vec<String> {
    let id = find(m, ztisite::is_legend)[0];
    creabim_geom::serviceslegend::drawing(id, "LEGENDA", m)
        .items
        .iter()
        .filter_map(|i| match i {
            PlanItem::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// A house with the architect's site plan on its sheet, a note and a
/// dimension in it, the public water main and sewer and the pipes to them.
fn project() -> (Document, ElementId) {
    let mut doc = Document::from_model(creabim_core::starter::starter_house());
    let (tx, _) = site_plan_sheet(doc.model()).unwrap();
    if !tx.ops.is_empty() {
        doc.commit(tx).unwrap();
    }
    let site = find(doc.model(), |v| {
        matches!(v.kind, creabim_core::ViewKind::Plan { .. }) && v.graphics.range.is_site()
    })[0];
    add(&mut doc, "Text", ElementKind::Note(note(site)));
    let d = Dimension::linear(
        site,
        HostPoint::free(DVec2::ZERO),
        HostPoint::free(DVec2::X * 5.0),
        1.0,
    );
    add(&mut doc, "Dimension", ElementKind::Dimension(d));
    use NetKind::*;
    use NetState::*;
    net(
        &mut doc,
        site,
        (Water, Existing, ""),
        [(-30.0, -20.0), (30.0, -20.0)],
    );
    net(
        &mut doc,
        site,
        (GasMedium, Existing, ""),
        [(-30.0, -22.0), (30.0, -22.0)],
    );
    net(
        &mut doc,
        site,
        (Water, Proposed, "D32x3"),
        [(1.0, -20.0), (1.0, -12.0)],
    );
    net(
        &mut doc,
        site,
        (Water, Proposed, "D32x3"),
        [(1.0, -12.0), (1.0, -5.0)],
    );
    net(
        &mut doc,
        site,
        (FoulSewer, ExistingConnection, "D160-2% (PVC-U)"),
        [(4.0, -20.0), (4.0, -12.0)],
    );
    (doc, site)
}

#[test]
fn the_plumbings_site_plan_is_the_architects_without_its_dimensions() {
    let (mut doc, site) = project();
    let before = doc.model().clone();
    let (tx, sheet) = zti_site_sheet(doc.model()).unwrap();
    doc.commit(tx).unwrap();
    let m = doc.model();
    let plan = find(m, ztisite::is_plan);
    assert_eq!(plan.len(), 1);
    let plan = plan[0];
    assert!(matches!(&m.get(sheet).unwrap().kind,
        ElementKind::Sheet(s) if s.number.starts_with("S01_ZTI_") && s.number.ends_with("_SIT")));
    assert_eq!(view_part(m, plan), Some("ZTI"));
    // its text came along, the dimension did not
    let written = |m: &Model, view: ElementId| {
        let n = |f: &dyn Fn(&ElementKind) -> bool| m.iter().filter(|e| f(&e.kind)).count();
        (
            n(&|k| matches!(k, ElementKind::Note(n) if n.view == view)),
            n(&|k| matches!(k, ElementKind::Dimension(d) if d.view == view)),
        )
    };
    assert_eq!(written(m, plan), (1, 0));
    assert_eq!(written(m, site), (1, 1));
    // the networks are in both
    let drawn = |view| {
        let d = creabim_geom::section::view_drawing(m, view).unwrap();
        m.iter()
            .filter(|e| matches!(&e.kind, ElementKind::Sketch(s) if s.net.is_some()))
            .filter(|e| d.items.iter().any(|i| i.id() == e.id))
            .count()
    };
    assert_eq!((drawn(site), drawn(plan)), (5, 5));
    // nothing of the architect's changed
    for e in before.iter() {
        assert_eq!(m.get(e.id), Some(e));
    }
    // a dimension of the plumber's stays out of the architect's plan
    let d = Dimension::linear(
        plan,
        HostPoint::free(DVec2::ZERO),
        HostPoint::free(DVec2::X * 3.0),
        1.0,
    );
    let own = add(&mut doc, "Dimension", ElementKind::Dimension(d));
    let shows = |view| {
        creabim_geom::section::view_drawing(doc.model(), view)
            .unwrap()
            .items
            .iter()
            .any(|i| i.id() == own)
    };
    assert!(shows(plan) && !shows(site));
    // asked again: the same sheet, nothing more
    let (tx, again) = zti_site_sheet(doc.model()).unwrap();
    assert!(tx.ops.is_empty() && again == sheet);
    // the architect's part finds its own plan and legend still
    let (tx, _) = site_plan_sheet(doc.model()).unwrap();
    assert!(tx.ops.is_empty());
}

#[test]
fn its_legend_groups_the_networks_as_the_offices() {
    let (mut doc, _) = project();
    let (tx, _) = zti_site_sheet(doc.model()).unwrap();
    doc.commit(tx).unwrap();
    let rows = ztisite::networks(doc.model());
    let groups: Vec<(Group, NetKind)> = rows.iter().map(|r| (r.group, r.net.kind)).collect();
    // the pipe off the main is the connection, the one behind it the plot's
    assert_eq!(
        groups,
        [
            (Group::Public, NetKind::GasMedium),
            (Group::Public, NetKind::Water),
            (Group::ExistingConnection, NetKind::FoulSewer),
            (Group::ProposedConnection, NetKind::Water),
            (Group::Site, NetKind::Water),
        ]
    );
    let t = legend(doc.model());
    for want in [
        "Public utility networks",
        "Public gas main, medium pressure",
        "Existing service connections",
        "Sewer connection - gravity, foul D160-2% (PVC-U)",
        "Water service connection D32x3",
        "Water pipe on the plot D32x3",
        "NOTE:",
    ] {
        assert!(t.iter().any(|x| x == want), "{want} in {t:?}");
    }
    // the building and the map are the architect's legend's
    assert!(!t.iter().any(|x| x == "SITE AND MAP"));
}

#[test]
fn its_legend_names_the_objects_without_their_maker() {
    use creabim_core::catalogue;
    let (mut doc, site) = project();
    let level = doc.model().levels().next().unwrap().0.id;
    let c = catalogue::soakaway::SoakawayConfig::default();
    let mut well = catalogue::starter("starter/site-tegra-600").unwrap();
    well.key = "own/well".into();
    well.name = "Vsakovacia studňa DN 1000".into();
    for (o, x) in [
        (catalogue::soakaway::soakaway(&c), 20.0),
        (catalogue::starter("starter/site-tegra-425").unwrap(), 24.0),
        (
            catalogue::starter("starter/site-electricity-pillar").unwrap(),
            26.0,
        ),
        (well, 28.0),
    ] {
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &o, level, DVec2::new(x, -8.0), 0.0);
        doc.commit(tx).unwrap();
        // the shaft told to be in the architect's site plan alone
        if x == 24.0 {
            let was = doc.model().get(id).unwrap().clone();
            let mut now = was.clone();
            if let ElementKind::Object(o) = &mut now.kind {
                o.drawings = Some(vec![site]);
                o.existing = true;
            }
            doc.commit(Transaction::new("t").replace(was, now)).unwrap();
        }
    }
    let (tx, _) = zti_site_sheet(doc.model()).unwrap();
    doc.commit(tx).unwrap();
    let plan = find(doc.model(), ztisite::is_plan)[0];
    let lines: Vec<String> = ztisite::objects(doc.model(), Some(plan))
        .into_iter()
        .map(|o| o.row.line)
        .collect();
    let has = |w: &str| lines.iter().any(|l| l.contains(w));
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(
        has("Proposed rainwater soakaway of plastic infiltration blocks 2,4 × 1,2 × 1,2 m"),
        "{lines:?}"
    );
    assert!(has("Existing PP sewer inspection chamber, diameter 425 mm"));
    assert!(has("Vsakovacia studňa DN 1000"));
    assert!(!has("Wavin") && !has("DRENBLOK") && !has("EKODREN"));
}
