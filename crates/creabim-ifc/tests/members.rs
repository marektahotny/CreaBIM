//! Columns, beams, roofs, stairs, railings and pipes go out with their own IFC
//! classes and come back from IFCX unchanged.

use creabim_core::mep::Pipe;
use creabim_core::{
    sample::sample_house, Beam, Column, Element, ElementKind, Landing, Model, Profile, Railing,
    Roof, RoofShape, Stair, Transaction,
};
use creabim_ifc::{export_ifc4, export_ifcx, import_ifcx, ExportOptions};
use glam::{DVec2, DVec3};

fn pipe(level: creabim_core::ElementId, system: &str, height_mm: Option<f64>) -> Pipe {
    Pipe {
        level,
        system: system.into(),
        start: DVec3::new(0.5, 0.5, 0.3),
        end: DVec3::new(4.5, 0.5, 0.3),
        pipe_type: "HERZ".into(),
        nominal_mm: 16.0,
        outer_mm: 20.0,
        inner_mm: 16.0,
        height_mm,
        insulation_mm: 9.0,
        insulation_set: false,
        mark: None,
        marks: Vec::new(),
        turn45: None,
        fits: vec![],
    }
}

fn with_members() -> Model {
    let mut m = sample_house();
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    let mut stair = Stair::new(level, DVec2::new(1.0, 1.0), 0.0);
    stair.landing = Some(Landing {
        after: 8,
        left: true,
    });
    let s = Element::new("Stair", ElementKind::Stair(stair));
    let sid = s.id;
    let rect = vec![
        DVec2::ZERO,
        DVec2::new(8.0, 0.0),
        DVec2::new(8.0, 6.0),
        DVec2::new(0.0, 6.0),
    ];
    Transaction::new("members")
        .insert(Element::new(
            "Column",
            ElementKind::Column(Column::new(
                level,
                DVec2::new(4.0, 3.0),
                Profile::Round { diameter: 0.3 },
            )),
        ))
        .insert(Element::new(
            "Beam",
            ElementKind::Beam(Beam::new(level, DVec2::ZERO, DVec2::new(8.0, 0.0))),
        ))
        .insert(Element::new(
            "Roof",
            ElementKind::Roof(Roof::new(level, rect, RoofShape::Hip)),
        ))
        .insert(s)
        .insert(Element::new(
            "Pipe",
            ElementKind::Pipe(pipe(level, "SV", None)),
        ))
        .insert(Element::new(
            "Duct",
            ElementKind::Pipe(pipe(level, "VZP", Some(200.0))),
        ))
        .apply(&mut m)
        .unwrap();
    let rail = Railing::along_stair(&m, sid, false).unwrap();
    Transaction::new("rail")
        .insert(Element::new("Railing", ElementKind::Railing(rail)))
        .apply(&mut m)
        .unwrap();
    m
}

#[test]
fn members_export_with_their_ifc4_classes() {
    let m = with_members();
    let text = export_ifc4(&m, &ExportOptions::default());
    for (class, kind) in [
        ("IFCCOLUMN(", ".COLUMN."),
        ("IFCBEAM(", ".BEAM."),
        ("IFCROOF(", ".HIP_ROOF."),
        ("IFCSTAIR(", ".QUARTER_TURN_STAIR."),
        ("IFCRAILING(", ".GUARDRAIL."),
        ("IFCPIPESEGMENT(", ".RIGIDSEGMENT."),
        ("IFCDUCTSEGMENT(", ".RIGIDSEGMENT."),
    ] {
        // the sample house has masses classed as columns and roofs too
        assert!(
            text.lines().any(|l| l.contains(class) && l.contains(kind)),
            "no {class} with {kind}"
        );
    }
    // every member is placed in a storey
    let contained = text
        .lines()
        .filter(|l| l.contains("IFCRELCONTAINEDINSPATIALSTRUCTURE"))
        .count();
    assert!(contained >= 1);
}

#[test]
fn members_round_trip_through_ifcx() {
    let m = with_members();
    let r = import_ifcx(&export_ifcx(&m)).unwrap();
    for e in m
        .iter()
        .filter(|e| creabim_core::members::is_member(&e.kind))
    {
        assert_eq!(r.model.get(e.id), Some(e), "{} changed", e.name);
    }
}

/// A valve on a pipe goes out as the class and predefined type of its kind.
#[test]
fn a_valve_exports_with_its_class() {
    let mut m = sample_house();
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    let p = Element::new("Pipe", ElementKind::Pipe(pipe(level, "SV", None)));
    let valve = creabim_core::mep::Valve::new(p.id, 0.5, "spatna");
    Transaction::new("valve")
        .insert(p)
        .insert(Element::new("Check valve", ElementKind::Valve(valve)))
        .apply(&mut m)
        .unwrap();
    let text = export_ifc4(&m, &ExportOptions::default());
    let line = text
        .lines()
        .find(|l| l.contains("IFCVALVE("))
        .expect("the valve is written");
    assert!(line.contains(".CHECK."), "{line}");
    assert!(text.contains("CreaBIM_Valve"));
}

/// Fittings chosen by hand at a pipe's end go out by name and code, and
/// come back with the pipe.
#[test]
fn fittings_chosen_by_hand_go_out_with_their_pipe() {
    use creabim_core::mep::{FittingKind, OwnFitting, OwnJoint};
    let mut m = sample_house();
    let level = m.levels().next().unwrap().0.id;
    let mut p = pipe(level, "SV", None);
    let elbow = OwnFitting {
        kind: FittingKind::Elbow,
        label: "Koleno 45°".into(),
        code: "E45".into(),
        d: vec![16.0],
        angle: Some(45.0),
    };
    p.fits = vec![OwnJoint {
        end: true,
        parts: vec![elbow.clone(), elbow],
    }];
    let e = Element::new("Pipe", ElementKind::Pipe(p));
    let id = e.id;
    Transaction::new("p").insert(e).apply(&mut m).unwrap();
    let ifc = export_ifc4(&m, &ExportOptions::default());
    assert!(ifc.contains("'CreaBIM_Fittings'"));
    assert!(ifc.contains("IFCPROPERTYSINGLEVALUE('End 2',$,"));
    let back = import_ifcx(&export_ifcx(&m)).unwrap();
    assert_eq!(back.model.get(id), m.get(id));
}

/// A lift goes out with its kind and its load, and comes back as it was.
#[test]
fn a_lift_goes_out_as_an_elevator_and_comes_back() {
    use creabim_core::lift::{Lift, LiftSide, KINDS};
    let mut m = sample_house();
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    let mut lift = Lift::new(level, glam::DVec2::new(30.0, 4.0), &KINDS[2]);
    lift.rotation = 30.0;
    lift.fire = true;
    lift.top_level = Some(lift.top(&m));
    lift.set_stop(level, 1.5, vec![LiftSide::Back]);
    let e = Element::new("Lift", ElementKind::Lift(Box::new(lift)));
    Transaction::new("lift")
        .insert(e.clone())
        .apply(&mut m)
        .unwrap();
    let text = export_ifc4(&m, &ExportOptions::default());
    assert!(text
        .lines()
        .any(|l| l.contains("IFCTRANSPORTELEMENT(") && l.contains(".ELEVATOR.")));
    assert!(text.contains("'CapacityWeight',$,IFCMASSMEASURE(630.)"));
    assert!(text.contains("'FireFightingLift',$,IFCBOOLEAN(.T.)"));
    let back = creabim_ifc::import_ifc(&text).unwrap().model;
    let found = back
        .iter()
        .find(|x| matches!(x.kind, ElementKind::Lift(_)))
        .expect("read back");
    let (ElementKind::Lift(a), ElementKind::Lift(b)) = (&found.kind, &e.kind) else {
        panic!()
    };
    assert_eq!((a.at, a.load, a.fire), (b.at, b.load, b.fire));
    assert_eq!((&a.stops, a.top_level), (&b.stops, b.top_level));
    let r = import_ifcx(&export_ifcx(&m)).unwrap();
    assert_eq!(r.model.get(e.id), Some(&e));
}

/// An escalator and a moving walkway go out as what they are and come back.
#[test]
fn an_escalator_and_a_walkway_go_out_and_come_back() {
    use creabim_core::escalator::{Escalator, KINDS};
    let mut m = sample_house();
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    for (i, k) in [&KINDS[0], &KINDS[4]].into_iter().enumerate() {
        let at = glam::DVec2::new(30.0, 4.0 * i as f64);
        let mut x = Escalator::new(level, at, 30.0, k);
        x.top_level = x.top(&m);
        let e = Element::new(k.label, ElementKind::Escalator(x));
        Transaction::new("x").insert(e).apply(&mut m).unwrap();
    }
    let text = export_ifc4(&m, &ExportOptions::default());
    for what in [".ESCALATOR.", ".MOVINGWALKWAY."] {
        assert!(text
            .lines()
            .any(|l| l.contains("IFCTRANSPORTELEMENT(") && l.contains(what)));
    }
    let all = |m: &creabim_core::Model| {
        let mut v: Vec<Escalator> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Escalator(x) => Some(x.clone()),
                _ => None,
            })
            .collect();
        v.sort_by_key(|x| x.walkway);
        v
    };
    let back = creabim_ifc::import_ifc(&text).unwrap().model;
    assert_eq!(all(&back), all(&m));
}

/// Ramps go out by their flights and turns and come back as they were.
#[test]
fn ramps_go_out_by_their_shape_and_come_back() {
    use creabim_core::ramp::RampShape;
    let mut m = sample_house();
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    for (i, shape) in RampShape::ALL.into_iter().enumerate() {
        let mut s = Stair::new_ramp(level, DVec2::new(30.0, 5.0 * i as f64), 0.0);
        s.height = Some(1.0);
        s.ramp_plan.as_mut().unwrap().shape = shape;
        let e = Element::new("Ramp", ElementKind::Stair(s));
        Transaction::new("r").insert(e).apply(&mut m).unwrap();
    }
    let text = export_ifc4(&m, &ExportOptions::default());
    for what in [
        ".STRAIGHT_RUN_RAMP.",
        ".TWO_STRAIGHT_RUN_RAMP.",
        ".QUARTER_TURN_RAMP.",
        ".HALF_TURN_RAMP.",
    ] {
        assert!(
            text.lines()
                .any(|l| l.contains("IFCRAMP(") && l.contains(what)),
            "{what}"
        );
    }
    let all = |m: &Model| {
        let mut v: Vec<Stair> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Stair(s) if s.ramp.is_some() => Some(s.clone()),
                _ => None,
            })
            .collect();
        v.sort_by(|a, b| a.start.y.total_cmp(&b.start.y));
        v
    };
    let back = creabim_ifc::import_ifc(&text).unwrap().model;
    assert_eq!(all(&back), all(&m));
}

/// Retaining walls go out as walls of their own kind and come back.
#[test]
fn a_retaining_wall_goes_out_and_comes_back() {
    use creabim_core::{drawpath::DrawnPath, retaining::RetainingWall};
    let mut m = sample_house();
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    let p = |x: f64, y: f64| glam::DVec2::new(x, y);
    let path = DrawnPath::open(
        vec![p(30.0, 0.0), p(35.0, 0.0), p(38.0, 4.0)],
        vec![0.0, 0.3],
    );
    let mut w = RetainingWall::new(level, path);
    w.height_end = Some(1.6);
    w.front_batter = 10.0;
    let e = Element::new("Retaining wall", ElementKind::RetainingWall(w));
    Transaction::new("w")
        .insert(e.clone())
        .apply(&mut m)
        .unwrap();
    let text = export_ifc4(&m, &ExportOptions::default());
    assert!(text
        .lines()
        .any(|l| l.contains("IFCWALL(") && l.contains(".RETAININGWALL.")));
    let back = creabim_ifc::import_ifc(&text).unwrap().model;
    let kinds: Vec<_> = back
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::RetainingWall(_)))
        .map(|e| e.kind.clone())
        .collect();
    assert_eq!(kinds, vec![e.kind.clone()]);
    let r = import_ifcx(&export_ifcx(&m)).unwrap();
    assert_eq!(r.model.get(e.id), Some(&e));
}

/// Fences go out as railings of their own kind, gates and all, and come
/// back.
#[test]
fn a_fence_goes_out_and_comes_back() {
    use creabim_core::fence::{Fence, Gate, GateKind, KINDS};
    let mut m = sample_house();
    let level = m
        .levels()
        .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
        .unwrap()
        .0
        .id;
    let p = |x: f64, y: f64| glam::DVec2::new(x, y);
    let path = creabim_core::drawpath::DrawnPath::open(
        vec![p(30.0, 0.0), p(40.0, 0.0), p(43.0, 6.0)],
        vec![0.0, 0.3],
    );
    let mut fences = vec![];
    for k in &KINDS {
        let mut f = Fence::new(level, path.clone());
        k.apply(&mut f);
        f.gates = vec![Gate::new(p(35.0, 0.0), GateKind::Cantilever)];
        let e = Element::new("Fence", ElementKind::Fence(Box::new(f)));
        Transaction::new("f")
            .insert(e.clone())
            .apply(&mut m)
            .unwrap();
        fences.push(e);
    }
    let text = export_ifc4(&m, &ExportOptions::default());
    let written = text
        .lines()
        .filter(|l| {
            l.contains("IFCRAILING(") && l.contains("'FENCE'") && l.contains(".USERDEFINED.")
        })
        .count();
    assert_eq!(written, KINDS.len());
    // each gate a door of its own, in the data standard's class of a gate
    let gates: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("IFCDOOR(") && l.contains(".GATE.,.SLIDING_TO_"))
        .collect();
    assert_eq!(gates.len(), KINDS.len());
    let class = text
        .lines()
        .find(|l| l.contains("IFCCLASSIFICATIONREFERENCE(") && l.contains("'QQF001'"))
        .and_then(|l| l.split('=').next())
        .unwrap()
        .trim();
    let members = text
        .lines()
        .find(|l| {
            l.contains("IFCRELASSOCIATESCLASSIFICATION(") && l.ends_with(&format!("{class});"))
        })
        .unwrap();
    for g in gates {
        let id = g.split('=').next().unwrap().trim();
        assert!(members.contains(id), "{id} {members}");
    }
    let doors = |m: &creabim_core::Model| {
        m.iter()
            .filter(|e| matches!(e.kind, ElementKind::Opening(_) | ElementKind::FreeMesh(_)))
            .count()
    };
    let back = creabim_ifc::import_ifc(&text).unwrap().model;
    assert_eq!(doors(&back), doors(&m), "a gate came back twice");
    let kinds: Vec<_> = back
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Fence(_)))
        .map(|e| e.kind.clone())
        .collect();
    assert_eq!(kinds.len(), KINDS.len());
    assert!(fences.iter().all(|e| kinds.contains(&e.kind)));
    let r = import_ifcx(&export_ifcx(&m)).unwrap();
    assert!(fences.iter().all(|e| r.model.get(e.id) == Some(e)));
}
