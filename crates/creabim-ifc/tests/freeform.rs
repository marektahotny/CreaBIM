//! Free forms through IFC: walls, slabs and members keep their class, and
//! CreaBIM reads them back with their own bodies and calculation data.

use creabim_core::sample::sample_house;
use creabim_core::{freeform, Document, ElementKind, Model};
use glam::DVec3;

#[test]
fn free_forms_come_back_from_ifc_with_their_bodies() {
    let mut doc = Document::from_model(sample_house());
    let ids: Vec<_> = doc
        .model()
        .iter()
        .filter(|e| freeform::refusal(doc.model(), e).is_none())
        .map(|e| e.id)
        .collect();
    let tx = creabim_geom::freeform::convert(doc.model(), &ids).unwrap();
    doc.commit(tx).unwrap();
    // one of them leaning and with a typed area
    let wall = *ids
        .iter()
        .find(|id| {
            let e = doc.model().get(**id).unwrap();
            matches!(e.kind, ElementKind::Wall(_)) && freeform::openings(doc.model(), e).0 > 0.1
        })
        .unwrap();
    doc.edit(wall, "lean", |e| {
        let f = e.free.as_mut().unwrap();
        f.data.area = Some(12.5);
        let m = &mut f.body.mesh;
        let top = m.vertices.iter().map(|v| v.z).fold(f64::MIN, f64::max);
        for v in &mut m.vertices {
            if v.z > top - 1e-6 {
                *v += DVec3::new(0.1, 0.1, 0.4);
            }
        }
    })
    .unwrap();
    let ifc = creabim_ifc::export_ifc4(doc.model(), &creabim_ifc::ExportOptions::default());
    let back: Model = creabim_ifc::import_ifc(&ifc).unwrap().model;
    for id in &ids {
        let (a, b) = (doc.model().get(*id).unwrap(), back.get(*id).unwrap());
        assert_eq!(
            std::mem::discriminant(&a.kind),
            std::mem::discriminant(&b.kind),
            "{}",
            a.name
        );
        let (fa, fb) = (a.free.as_deref().unwrap(), b.free.as_deref().unwrap());
        assert_eq!((&fa.body.mesh, &fa.data), (&fb.body.mesh, &fb.data));
        // its doors and windows are in it still
        assert!(
            (freeform::openings(doc.model(), a).0 - freeform::openings(&back, b).0).abs() < 1e-6
        );
    }
}
