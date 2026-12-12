//! Files of CreaBIM's Revit add-in (format creabim-revit-family) read into
//! objects of the element library: each type one object, the maker and the
//! family file its source, pipe connectors as Connection parts, its height
//! kept. The families here are made up for the test, not real products.

use creabim_core::objects::{Mount, ObjectCategory};
use creabim_ifc::import_revit_family;

/// A box `w` × `d` × `h` m standing `z` above the level, its back at y = 0.
fn boxed(w: f64, d: f64, h: f64, z: f64) -> String {
    let (x0, x1, y0, y1, z0, z1) = (-w / 2.0, w / 2.0, -d, 0.0, z, z + h);
    let v = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let t = [
        0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 1, 2, 6, 1, 6, 5, 2, 3, 7, 2, 7, 6,
        3, 0, 4, 3, 4, 7,
    ];
    let vs: Vec<String> = v.iter().flatten().map(|x| x.to_string()).collect();
    let ts: Vec<String> = t.iter().map(|x| x.to_string()).collect();
    format!(
        r#"{{"material":"Keramika","color":[250,250,250],"transparency":0,"vertices":[{}],"triangles":[{}]}}"#,
        vs.join(","),
        ts.join(",")
    )
}

fn family(placed: &str, category: &str, types: &str) -> String {
    format!(
        r#"{{"format":"creabim-revit-family","version":1,"revit":"2027","file":"Test_Umyvadlo.rfa",
        "family":"Test_Umyvadlo","category":"{category}","categoryName":"Zařizovací předměty",
        "placement":"OneLevelBased","hosting":"none","placedOn":"{placed}","ceilingHeight":2.7,
        "types":[{types}],"notes":[]}}"#
    )
}

#[test]
fn a_wall_hung_basin_keeps_its_height_maker_and_connections() {
    let t = format!(
        r#"{{"name":"600","manufacturer":"Výrobca","model":"M-600","description":"Umývadlo 600",
        "parts":[{}],
        "connectors":[
          {{"domain":"DomainPiping","system":"DomesticColdWater","shape":"Round","diameter":0.015,"origin":[-0.1,0.0,0.55],"direction":[0,1,0]}},
          {{"domain":"DomainPiping","system":"DomesticHotWater","shape":"Round","diameter":0.015,"origin":[0.1,0.0,0.55],"direction":[0,1,0]}},
          {{"domain":"DomainPiping","system":"Sanitary","shape":"Round","diameter":0.05,"origin":[0.0,0.0,0.5],"direction":[0,1,0]}},
          {{"domain":"DomainPiping","system":"Vent","shape":"Round","diameter":0.05,"origin":[0.0,0.0,0.5],"direction":[0,1,0]}}
        ]}}"#,
        boxed(0.6, 0.45, 0.15, 0.7)
    );
    let r = import_revit_family(&family("Level", "OST_PlumbingFixtures", &t)).unwrap();
    assert_eq!(r.schema, "Revit 2027");
    assert_eq!(r.objects.len(), 1, "{:?}", r.notes);
    let c = &r.objects[0];
    assert_eq!(c.key, "kniznica/rfa-vyrobca-m-600-600");
    assert_eq!(c.name, "Test Umyvadlo 600");
    assert_eq!(
        c.source,
        "Výrobca M-600; Revit rodina Test_Umyvadlo.rfa, typ 600"
    );
    assert_eq!(c.object.category, ObjectCategory::Bathroom);
    assert_eq!(c.object.ifc.class, "IfcSanitaryTerminal");
    assert_eq!(c.object.ifc.predefined, "WASHHANDBASIN");
    assert_eq!(c.object.mount, Mount::Wall);
    // heights above the floor kept, as the built-in basins keep theirs
    assert!(c.object.offset.abs() < 1e-9, "{}", c.object.offset);
    assert_eq!(
        c.connection_names(),
        vec![
            "Connection K DN50",
            "Connection SV DN15",
            "Connection TV DN15"
        ]
    );
    assert!(r.notes.iter().any(|n| n.contains("Vent")), "{:?}", r.notes);
    c.check_library().unwrap();
    // set on the object's origin: back edge's middle, on its floor
    let s = c.object.size();
    assert!(
        (s.x - 0.6).abs() < 1e-9 && (s.y - 0.461).abs() < 1e-9,
        "{s}"
    );
    let k = c
        .object
        .parts
        .iter()
        .find(|p| p.name == "Connection K DN50")
        .unwrap();
    let top = k.mesh.vertices.iter().map(|v| v.z).fold(f64::MIN, f64::max);
    assert!((top - 0.5).abs() < 1e-9);
    // the body's back on y = 0, the stubs reaching into the wall
    let (lo, hi) = c.object.bounds();
    assert!(
        (lo.z - 0.48).abs() < 1e-9 && (hi.z - 0.85).abs() < 1e-9,
        "{lo} {hi}"
    );
    assert!((hi.y - 0.011).abs() < 1e-9, "{lo} {hi}");
}

#[test]
fn a_ceiling_family_hangs_below_the_ceiling_and_types_get_own_keys() {
    let a = format!(r#"{{"name":"A","parts":[{}]}}"#, boxed(0.3, 0.3, 0.1, 2.5));
    let b = format!(r#"{{"name":"B","parts":[{}]}}"#, boxed(0.3, 0.3, 0.1, 2.6));
    let r = import_revit_family(&family(
        "CeilingFace",
        "OST_LightingFixtures",
        &format!("{a},{b}"),
    ))
    .unwrap();
    assert_eq!(r.objects.len(), 2);
    let (x, y) = (&r.objects[0], &r.objects[1]);
    assert_ne!(x.key, y.key);
    assert_eq!(x.object.mount, Mount::Ceiling);
    assert_eq!(x.object.category, ObjectCategory::Lighting);
    assert!((x.object.offset - 0.1).abs() < 1e-9);
    assert!(y.object.offset.abs() < 1e-9);
    // no maker named: the family file is the source
    assert_eq!(x.source, "Revit rodina Test_Umyvadlo.rfa, typ A");
}

#[test]
fn files_that_are_not_the_add_ins_or_are_broken_are_refused() {
    assert!(import_revit_family("{}").is_err());
    assert!(import_revit_family("not json").is_err());
    let newer = family("Level", "OST_GenericModel", "").replace("\"version\":1", "\"version\":9");
    assert!(import_revit_family(&newer).unwrap_err().contains("newer"));
    // a triangle naming a point that is not there: the type is left out, told why
    let bad = r#"{"name":"X","parts":[{"vertices":[0,0,0,1,0,0,0,1,0],"triangles":[0,1,7]}]}"#;
    let r = import_revit_family(&family("Level", "OST_GenericModel", bad)).unwrap();
    assert!(r.objects.is_empty());
    assert!(
        r.notes.iter().any(|n| n.contains("triangle")),
        "{:?}",
        r.notes
    );
}

#[test]
fn the_family_names_its_ifc_class_for_export() {
    let t = format!(
        r#"{{"name":"T","ifcExportAs":"IfcSpaceHeaterType.RADIATOR","parts":[{}]}}"#,
        boxed(1.0, 0.1, 0.6, 0.15)
    );
    let r = import_revit_family(&family("Level", "OST_MechanicalEquipment", &t)).unwrap();
    let o = &r.objects[0].object;
    assert_eq!(
        (o.ifc.class.as_str(), o.ifc.predefined.as_str()),
        ("IfcSpaceHeater", "RADIATOR")
    );
    assert_eq!(o.category, ObjectCategory::Hvac);
}
