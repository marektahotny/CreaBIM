//! Existing buildings of a plot, its paving by parcels and a surveyor's
//! drawing in the site plan and its legend (George 2026-12-30).

use creabim_core::reference::{RefSource, Reference};
use creabim_core::site::{OnPlot, Pattern, Site, SiteForm};
use creabim_core::{Document, Element, ElementId, ElementKind, Model, Transaction, View};
use creabim_geom::plan::PlanItem;
use glam::DVec2;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Vec<DVec2> {
    vec![
        DVec2::new(x, y),
        DVec2::new(x + w, y),
        DVec2::new(x + w, y + h),
        DVec2::new(x, y + h),
    ]
}

/// The map: the plot 10/1 round the sample house (it is about the
/// origin), and 10/2 west of it, beyond x = -40.
fn map(_: &Model) -> Vec<(String, Vec<DVec2>)> {
    vec![
        ("10/1".into(), rect(-40.0, -60.0, 120.0, 120.0)),
        ("10/2".into(), rect(-100.0, -60.0, 60.0, 120.0)),
    ]
}

/// The references draw one red line each.
fn drawn(model: &Model, view: ElementId, over: bool) -> Vec<PlanItem> {
    creabim_core::reference::in_view(model, view)
        .into_iter()
        .filter(|(_, r)| r.over == over)
        .map(|(id, _)| PlanItem::Curve {
            id,
            points: vec![DVec2::ZERO, DVec2::X],
            rgb: [1.0, 0.0, 0.0],
            dashed: false,
            width: 0.0,
        })
        .collect()
}

struct Set {
    doc: Document,
    level: ElementId,
    plan: ElementId,
    legend: ElementId,
}

fn set() -> Set {
    creabim_geom::parcels::set_provider(map);
    creabim_geom::refs::set_provider(drawn);
    let m = creabim_core::starter::starter_house();
    let info = creabim_core::ProjectInfo {
        plot_area: Some(1000.0),
        parcels: "10/1".into(),
        ..Default::default()
    };
    let m = Model::from_elements(
        m.iter()
            .filter(|e| !matches!(e.kind, ElementKind::Project(_) | ElementKind::Site(_)))
            .cloned()
            .chain([Element::new("Project", ElementKind::Project(info))]),
    )
    .unwrap();
    let mut doc = Document::from_model(m);
    let level = doc.model().levels().next().unwrap().0.id;
    // one site plan alone
    let old: Vec<Element> = doc
        .model()
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::View(v) if v.graphics.range.is_site()))
        .cloned()
        .collect();
    assert!(old.len() <= 1);
    let plan = match old.first() {
        Some(e) => e.id,
        None => {
            let mut v = View::plan(level);
            v.graphics.range.from_above = true;
            v.graphics.range.footprint = true;
            let e = Element::new("Site", ElementKind::View(v));
            let id = e.id;
            doc.commit(Transaction::new("t").insert(e)).unwrap();
            id
        }
    };
    let mut v = View::schedule(creabim_core::ScheduleCategory::ServicesLegend);
    v.site_legend = true;
    let legend = Element::new("Legend", ElementKind::View(v));
    let id = legend.id;
    doc.commit(Transaction::new("t").insert(legend)).unwrap();
    Set {
        doc,
        level,
        plan,
        legend: id,
    }
}

impl Set {
    fn add(&mut self, name: &str, k: ElementKind) -> ElementId {
        let e = Element::new(name, k);
        let id = e.id;
        self.doc.commit(Transaction::new("t").insert(e)).unwrap();
        id
    }

    fn change(&mut self, id: ElementId, f: impl FnOnce(&mut Element)) {
        let was = self.doc.model().get(id).unwrap().clone();
        let mut now = was.clone();
        f(&mut now);
        self.doc
            .commit(Transaction::new("t").replace(was, now))
            .unwrap();
    }

    fn legend(&self) -> Vec<String> {
        creabim_geom::serviceslegend::drawing(self.legend, "Legend", self.doc.model())
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn says(&self, words: &str) -> bool {
        self.legend().iter().any(|t| t == words)
    }

    fn figures(&self) -> creabim_geom::summary::Figures {
        creabim_geom::summary::figures(self.doc.model())
    }

    fn in_plan(&self, id: ElementId) -> bool {
        creabim_geom::section::view_drawing(self.doc.model(), self.plan)
            .unwrap()
            .items
            .iter()
            .any(|i| i.id() == id)
    }
}

const OWN: &str = "existing building on the plot";
const NEXT: &str = "existing building on a neighbouring plot";

#[test]
fn an_existing_building_counts_and_a_neighbours_does_not() {
    let mut s = set();
    let before = s.figures();
    assert_eq!(before.existing, 0.0);
    assert!(!s.says(OWN) && !s.says(NEXT));

    let next = s.add(
        "N",
        ElementKind::Site(Site::building(s.level, rect(60.0, 40.0, 10.0, 5.0), true)),
    );
    let f = s.figures();
    assert_eq!((f.existing, f.covered()), (0.0, before.covered()));
    assert_eq!(f.coverage(), before.coverage());
    assert!(!s.says(OWN) && s.says(NEXT));

    let own = s.add(
        "O",
        ElementKind::Site(Site::building(s.level, rect(30.0, 40.0, 10.0, 8.0), false)),
    );
    let f = s.figures();
    assert!((f.existing - 80.0).abs() < 1e-6, "{}", f.existing);
    assert!((f.coverage().unwrap() - before.coverage().unwrap() - 0.08).abs() < 1e-9);
    assert!((f.covered() - before.covered() - 80.0).abs() < 1e-6);
    assert!(s.says(OWN) && s.says(NEXT));
    assert!(s.in_plan(own) && s.in_plan(next));
    let table: Vec<String> = creabim_geom::sitetables::area_data(s.doc.model())
        .areas
        .into_iter()
        .map(|r| r.0)
        .collect();
    for row in [
        "Built-up area of the proposed building",
        "Built-up area of existing buildings",
        "Built-up area in all",
    ] {
        assert!(table.iter().any(|t| t == row), "{row} not in {table:?}");
    }

    // they lie on the map, so they go with it when the ground moves
    let ground = creabim_core::mapgroup::ground_sketches(s.doc.model());
    assert!(ground.contains(&own) && ground.contains(&next));

    // one drawn twice over another counts once
    s.add(
        "O2",
        ElementKind::Site(Site::building(s.level, rect(35.0, 40.0, 10.0, 8.0), false)),
    );
    assert!((s.figures().existing - 120.0).abs() < 1e-6);
}

#[test]
fn a_mass_drawn_already_can_be_marked_as_one() {
    let mut s = set();
    let mesh = creabim_core::MassForm::default()
        .mass(Some(s.level), &rect(30.0, 40.0, 10.0, 8.0), 0.0)
        .unwrap();
    let id = s.add("House", ElementKind::FreeMesh(mesh));
    let mark = |e: &mut Element, next: bool| {
        if let ElementKind::FreeMesh(m) = &mut e.kind {
            m.context = true;
            m.existing = Some(creabim_core::site::Existing::new(next));
        }
    };
    assert_eq!(s.figures().existing, 0.0);
    s.change(id, |e| mark(e, false));
    let f = s.figures();
    assert!((f.existing - 80.0).abs() < 1e-6, "{}", f.existing);
    assert!(s.says(OWN) && s.in_plan(id));
    s.change(id, |e| mark(e, true));
    assert_eq!(s.figures().existing, 0.0);
    assert!(s.says(NEXT) && !s.says(OWN));
}

#[test]
fn paving_counts_on_the_plots_parcels_only() {
    let mut s = set();
    let before = s.figures().covered();
    let park = |x: f64| rect(x, 40.0, 7.5, 5.0);
    let area = |l, x| ElementKind::Site(Site::area(l, park(x), 0.1, Pattern::None));
    s.add("On the plot", area(s.level, 0.0));
    let f = s.figures();
    assert!((f.paved - 37.5).abs() < 1e-6 && f.paved_elsewhere == 0.0);

    let away = s.add("Next door", area(s.level, -80.0));
    let f = s.figures();
    assert!((f.paved - 37.5).abs() < 1e-6, "{}", f.paved);
    assert!((f.paved_elsewhere - 37.5).abs() < 1e-6);
    assert_eq!(f.paved_on, ["10/2"]);
    assert!((f.covered() - before - 37.5).abs() < 1e-6);

    // over the boundary only its part on the plot
    s.add("Across", area(s.level, -42.5));
    let f = s.figures();
    assert!((f.paved - 37.5 - 25.0).abs() < 1e-6, "{}", f.paved);

    // and by hand
    s.change(away, |e| {
        if let ElementKind::Site(Site {
            form: SiteForm::Area { on_plot, .. },
            ..
        }) = &mut e.kind
        {
            *on_plot = OnPlot::Yes;
        }
    });
    assert!((s.figures().paved - 37.5 * 2.0 - 25.0).abs() < 1e-6);
}

/// The old house stands on the parcel next to the new one's: it is drawn
/// and in the legend, and none of it counts; a garage over the boundary
/// counts by its part on the plot (George 2026-12-30).
#[test]
fn an_existing_building_counts_on_the_plots_parcels_only() {
    let mut s = set();
    let before = s.figures();
    s.add(
        "Old house",
        ElementKind::Site(Site::building(s.level, rect(-70.0, 10.0, 10.0, 8.0), false)),
    );
    let f = s.figures();
    assert_eq!((f.existing, f.coverage()), (0.0, before.coverage()));
    assert_eq!(f.covered(), before.covered());
    assert!(s.says(OWN));
    s.add(
        "Garage",
        ElementKind::Site(Site::building(s.level, rect(-44.0, 30.0, 10.0, 5.0), false)),
    );
    let f = s.figures();
    assert!((f.existing - 30.0).abs() < 1e-6, "{}", f.existing);
}

#[test]
fn a_surveyors_drawing_is_in_the_legend_under_its_own_name() {
    let mut s = set();
    let r = Reference::new(
        RefSource::Dxf {
            path: "123_26.dxf".into(),
            unit: Some(1.0),
        },
        vec![s.plan],
    );
    let id = s.add("123_26.dxf", ElementKind::Reference(r));
    // a file's name is none for a legend
    assert!(s.says("Geodetic survey"));
    s.change(id, |e| e.name = "Zameranie Novák".into());
    assert!(s.says("Zameranie Novák") && !s.says("Geodetic survey"));
    let red = creabim_geom::serviceslegend::drawing(s.legend, "Legend", s.doc.model())
        .items
        .iter()
        .any(|i| matches!(i, PlanItem::Curve { rgb, .. } if *rgb == [1.0, 0.0, 0.0]));
    assert!(red, "its line has the colour it is drawn in");
    s.change(id, |e| {
        if let ElementKind::Reference(r) = &mut e.kind {
            r.no_legend = true;
        }
    });
    assert!(!s.says("Zameranie Novák"));
}

/// Files saved before keep their paving and references as they were.
#[test]
fn older_files_read_as_before() {
    let s = set();
    let area = Site::area(s.level, rect(0.0, 0.0, 2.0, 2.0), 0.1, Pattern::None);
    let text = serde_json::to_string(&area).unwrap();
    assert!(!text.contains("on_plot"), "{text}");
    assert_eq!(serde_json::from_str::<Site>(&text).unwrap(), area);
    let r = Reference::new(
        RefSource::Dxf {
            path: "a.dxf".into(),
            unit: None,
        },
        vec![],
    );
    let text = serde_json::to_string(&r).unwrap();
    assert!(!text.contains("no_legend"), "{text}");
}
