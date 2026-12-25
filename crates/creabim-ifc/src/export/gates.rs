//! The gates of a fence in the IFC file: each an `IfcDoor` GATE of its own
//! that its fence is made up of, in the data standard's class of a gate
//! (George 2026-12-25: every element is to have its right class). Read
//! back, they come with their fence.

use super::dss::Classed;
use super::{tessellate, Ctx};
use crate::step::{list, real, string, Ref};
use creabim_core::fence::{Fence, GateKind, GatePlace};
use creabim_core::{dss, Element, Model};
use creabim_geom::TriMesh;
use glam::{DVec2, DVec3};

/// The gates of fence `e`, written as `fence` (its record and placement),
/// on a storey at `z0`.
pub(super) fn write(
    c: &mut Ctx,
    model: &Model,
    e: &Element,
    f: &Fence,
    bodies: &[(GatePlace, TriMesh)],
    (fence, at): (Ref, Ref),
    z0: f64,
) -> Vec<Classed> {
    if bodies.is_empty() {
        return vec![];
    }
    let phases = dss::project_phases(model);
    let mut out = vec![];
    for g in dss::fence_gates(model, &phases, f) {
        let Some((place, mesh)) = bodies.iter().find(|(p, _)| p.gate == g.gate) else {
            continue;
        };
        let own = &f.gates[g.gate];
        // its y axis points the way it opens, as IFC has a door's
        let (from, x) = if own.right {
            (place.b, -place.dir())
        } else {
            (place.a, place.dir())
        };
        let from = from.extend(place.ground);
        let pl = c.local_placement(Some(at), from - DVec3::Z * z0, Some(x.extend(0.0)));
        let body = tessellate(c, mesh, |p| {
            let q = p - from;
            let across = DVec2::new(q.x, q.y);
            DVec3::new(across.dot(x), across.dot(x.perp()), q.z)
        });
        let shape = c.shape("Tessellation", &[body]);
        let operation = match (own.kind, own.left()) {
            (GateKind::Wicket, true) => ".SINGLE_SWING_LEFT.",
            (GateKind::Wicket, false) => ".SINGLE_SWING_RIGHT.",
            (GateKind::Double, _) => ".DOUBLE_DOOR_SINGLE_SWING.",
            (_, true) => ".SLIDING_TO_LEFT.",
            (_, false) => ".SLIDING_TO_RIGHT.",
        };
        let id =
            creabim_geom::ufhpipes::id_of(&format!("creabim:fence-gate:{}:{}", e.id.0, g.gate));
        let door = c.w.add(
            "IFCDOOR",
            format!(
                "{},$,{},$,$,{pl},{shape},$,{},{},.GATE.,{operation},$",
                string(&id.ifc_guid()),
                string(&format!("{} – {}", e.name, g.name)),
                real(place.top - place.ground),
                real(place.width()),
            ),
        );
        out.push((door, g.class, g.props));
    }
    let doors: Vec<Ref> = out.iter().map(|d| d.0).collect();
    if !doors.is_empty() {
        let guid = c.guid();
        c.w.add(
            "IFCRELAGGREGATES",
            format!("{guid},$,$,$,{fence},{}", list(&doors)),
        );
    }
    out
}
