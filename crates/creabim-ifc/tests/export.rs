use creabim_core::sample::sample_house;
use creabim_ifc::{export_ifc4, ExportOptions};

#[test]
fn sample_house_exports_a_complete_ifc4_file() {
    let model = sample_house();
    let ifc = export_ifc4(&model, &ExportOptions::default());
    assert!(ifc.starts_with("ISO-10303-21;"));
    assert!(ifc.contains("FILE_SCHEMA(('IFC4'));"));
    assert!(ifc.trim_end().ends_with("END-ISO-10303-21;"));

    let count = |entity: &str| ifc.matches(&format!("={entity}(")).count();
    assert_eq!(count("IFCPROJECT"), 1);
    assert_eq!(count("IFCBUILDINGSTOREY"), 2);
    assert_eq!(count("IFCWALL"), 9);
    assert_eq!(count("IFCSLAB"), 2);
    assert_eq!(count("IFCDOOR"), 2);
    assert_eq!(count("IFCWINDOW"), 11);
    assert_eq!(count("IFCOPENINGELEMENT"), 13);
    assert_eq!(count("IFCRELVOIDSELEMENT"), 13);
    assert_eq!(count("IFCRELFILLSELEMENT"), 13);
    assert_eq!(count("IFCROOF"), 1);
    assert_eq!(count("IFCMATERIAL"), 4);
    assert_eq!(count("IFCRELASSOCIATESMATERIAL"), 4);

    // Element GlobalIds are the model's own ids, so re-exports keep identity.
    for e in model.iter().filter(|e| e.ifc_class() == "IfcWall") {
        assert!(ifc.contains(&format!("'{}'", e.id.ifc_guid())));
    }
}

#[test]
fn a_shaped_head_is_cut_and_built_to_its_outline() {
    use creabim_core::headshape::{Head, HeadKind};
    let mut doc = creabim_core::Document::from_model(sample_house());
    let before = export_ifc4(doc.model(), &ExportOptions::default());
    let window = doc
        .model()
        .iter()
        .find(|e| e.ifc_class() == "IfcWindow")
        .unwrap()
        .id;
    doc.edit(window, "Head shape", |e| {
        if let creabim_core::ElementKind::Opening(o) = &mut e.kind {
            o.head = Some(Head::new(HeadKind::Round));
        }
    })
    .unwrap();
    let after = export_ifc4(doc.model(), &ExportOptions::default());
    let count = |ifc: &str, entity: &str| ifc.matches(&format!("={entity}(")).count();
    // the hole and the frame and glass follow the arch
    assert!(
        count(&after, "IFCARBITRARYCLOSEDPROFILEDEF")
            >= count(&before, "IFCARBITRARYCLOSEDPROFILEDEF") + 3
    );
    assert_eq!(
        count(&after, "IFCOPENINGELEMENT"),
        count(&before, "IFCOPENINGELEMENT")
    );
}
