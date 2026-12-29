//! The plasterboard pre-wall of a wall-hung WC in the IFC file: an
//! `IfcCovering` CLADDING of its own that the WC is made up of, in the
//! data standard's class of a lining (George 2026-12-29). Read back, it
//! comes with its WC.

use super::dss::Classed;
use super::{Ctx, Looks, Prop};
use crate::step::{list, string, Ref};
use creabim_core::dss::FencedGate;
use creabim_core::{prewall, Element, Model};
use glam::DVec3;

/// The pre-wall `p` of WC `e`, written as `wc` (its record and placement).
pub(super) fn write(
    c: &mut Ctx,
    model: &Model,
    e: &Element,
    (wc, at): (Ref, Ref),
    looks: &Looks,
    p: FencedGate,
) -> Classed {
    let pl = c.local_placement(Some(at), DVec3::ZERO, None);
    let parts = prewall::parts(model, e);
    let items: Vec<Ref> = parts
        .iter()
        .map(|p| super::face_set(c, &p.mesh, p.material, looks))
        .collect();
    let shape = c.shape("Tessellation", &items);
    let id = creabim_geom::ufhpipes::id_of(&format!("creabim:prewall:{}", e.id.0));
    let covering = c.w.add(
        "IFCCOVERING",
        format!(
            "{},$,{},$,$,{pl},{shape},$,.CLADDING.",
            string(&id.ifc_guid()),
            string(&format!("{} – {}", e.name, p.name)),
        ),
    );
    let material = parts
        .first()
        .and_then(|p| p.material)
        .and_then(|m| looks.materials.get(&m));
    if let Some(m) = material {
        let g = c.guid();
        c.w.add(
            "IFCRELASSOCIATESMATERIAL",
            format!("{g},$,$,$,({covering}),{m}"),
        );
    }
    let kind = [("Kind", Prop::Text("PreWall".into()))];
    c.pset_on(&[covering], crate::import::MEMBER_PSET, &kind);
    let g = c.guid();
    c.w.add(
        "IFCRELAGGREGATES",
        format!("{g},$,$,$,{wc},{}", list([covering])),
    );
    (covering, p.class, p.props)
}
