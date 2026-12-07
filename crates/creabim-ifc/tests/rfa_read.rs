//! Revit families read without Revit (the `creabim-rfa` reader's output,
//! import/rfa.rs), and the pipe connections given in the import window.

use creabim_ifc::{connections_of, import_rfa_read, set_connections, Connection};
use glam::DVec3;

/// A box 450 × 300 × 700 mm centred on the family's origin, as RvtIO
/// gives a solid: points in metres, triangles.
fn box_geometry(id: i64) -> serde_json::Value {
    let (x, y, z) = (0.225, 0.15, 0.7);
    let mut v = vec![];
    for k in 0..8 {
        v.push(if k & 1 == 0 { -x } else { x });
        v.push(if k & 2 == 0 { -y } else { y });
        v.push(if k & 4 == 0 { 0.0 } else { z });
    }
    let quads = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut i = vec![];
    for q in quads {
        i.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    }
    serde_json::json!({"Id": id, "Vertices": v, "Indices": i})
}

fn read_file() -> String {
    let atom = r#"<?xml version="1.0" encoding="UTF-8"?>
<entry xmlns="http://www.w3.org/2005/Atom" xmlns:A="urn:schemas-autodesk-com:partatom"><title>Zvlhcovac</title>
<category><term>Mechanická zařízení</term><scheme>adsk:revit:grouping</scheme></category>
<link rel="design-2d"><A:design-file><A:product-version>2027</A:product-version></A:design-file></link>
<A:family type="user">
<A:part type="user"><title>T 18</title><Šírka type="custom" units="mm">450</Šírka><Výška type="custom" units="mm">700</Výška></A:part>
<A:part type="user"><title>T 18 400V</title><Šírka type="custom" units="mm">450</Šírka><Výška type="custom" units="mm">700</Výška></A:part>
<A:part type="user"><title>T 30</title><Šírka type="custom" units="mm">600</Šírka><Výška type="custom" units="mm">700</Výška></A:part>
</A:family></entry>"#;
    let params = |model: &str| {
        serde_json::json!([
            {"Name": "ALL_MODEL_MANUFACTURER", "Text": "ELAPP, s.r.o."},
            {"Name": "ALL_MODEL_MODEL", "Text": model},
            {"Name": "ALL_MODEL_DESCRIPTION", "Text": "Parný zvlhčovač"},
        ])
    };
    let refused = serde_json::json!({"Code": "unsupported-construct", "Detail": "…"});
    serde_json::json!({
        "format": "creabim-rfa-read",
        "version": 1,
        "reader": "RvtIO 0.7.0.0",
        "file": "Zvlhcovac.rfa",
        "partAtom": atom,
        "scene": {
            "Geometries": [box_geometry(1)],
            "Instances": [{"GeometryId": 1, "Transform": [1,0,0, 0,1,0, 0,0,1, 0,0,0], "MaterialId": null}],
            "Materials": [],
        },
        "familyTypes": {
            "SavedIndex": 0,
            "Types": [
                {"Name": "T 18", "Parameters": params("EA 118"), "Instances": null, "Refusal": null},
                {"Name": "T 18 400V", "Parameters": params("EA 118 400V"), "Instances": null, "Refusal": refused},
                {"Name": "T 30", "Parameters": params("EA 130"), "Instances": null, "Refusal": refused},
            ],
            "Geometries": [],
            "Materials": [],
        },
        "diagnostics": [],
    })
    .to_string()
}

#[test]
fn types_of_the_saved_sizes_are_read_others_left_out_with_the_reason() {
    let r = import_rfa_read(&read_file()).unwrap();
    assert_eq!(r.schema, "Revit 2027, RvtIO 0.7.0.0");
    let names: Vec<&str> = r.objects.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?} {:?}", r.notes);
    assert!(r.objects.iter().all(|o| o.key.starts_with("kniznica/rfa-")));
    assert!(r.objects[0].source.contains("ELAPP, s.r.o. EA 118"));
    assert!(r.objects[0].source.contains("Zvlhcovac.rfa"));
    assert_eq!(
        r.objects[0].object.category,
        creabim_core::objects::ObjectCategory::Hvac
    );
    // its back on the wall (y 0), its middle across, standing on the floor
    let s = r.objects[1].object.size();
    assert!((s.x - 0.45).abs() < 1e-9 && (s.y - 0.3).abs() < 1e-9 && (s.z - 0.7).abs() < 1e-9);
    let notes = r.notes.join("\n");
    assert!(
        notes.contains("T 18 400V: the shape is the saved type's T 18"),
        "{notes}"
    );
    assert!(
        notes.contains("T 30: the shape of this type could not be read without Revit"),
        "{notes}"
    );
    assert!(notes.contains("give them before adding"), "{notes}");
    for o in &r.objects {
        assert!(connections_of(o).is_empty());
    }
}

#[test]
fn connections_given_become_the_parts_the_calculations_join_pipes_to() {
    let r = import_rfa_read(&read_file()).unwrap();
    let mut c = r.objects[0].clone();
    let parts = c.object.parts.len();
    let list = [
        Connection {
            system: "SV",
            dn: 15,
            at: DVec3::new(-0.15, -0.02, 0.1),
        },
        Connection {
            system: "K",
            dn: 40,
            at: DVec3::new(0.1, -0.05, 0.0),
        },
    ];
    set_connections(&mut c, &list);
    assert_eq!(c.object.parts.len(), parts + 2);
    assert_eq!(c.materials.len(), c.object.parts.len());
    let back = connections_of(&c);
    assert_eq!(back.len(), 2);
    for (a, b) in back.iter().zip(&list) {
        assert_eq!((a.system, a.dn), (b.system, b.dn));
        assert!((a.at - b.at).length() < 1e-9, "{a:?} {b:?}");
    }
    // the fixture code reads them the same
    let k = creabim_core::fixture::part_connectors(&c.object);
    assert_eq!(k.len(), 2);
    // given again: replaced, not added
    set_connections(&mut c, &list[..1]);
    assert_eq!(c.object.parts.len(), parts + 1);
    assert_eq!(c.materials.len(), c.object.parts.len());
    assert!(c.check_library().is_ok());
}
