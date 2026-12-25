//! The underfloor heating's loops in the IFC file: not as pipes (George
//! 2026-11-30: "hady budu uvedene len ako sucast podlahoveho vykurovania,
//! tam nepotrebujem relane potrubia. ale skus ich zatriedit do DSS") but
//! each loop, and each loop off a return heating a room with none, one
//! `IfcSpaceHeater` with no body, in the data standard's class EPA001
//! "vykurovacia plocha" with the template's values the design knows.

use super::Ctx;
use crate::step::{string, Ref};
use creabim_core::dss::{self, Filled, Source, Value};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec3;
use std::collections::HashMap;

/// The DSS class of a heating surface.
pub const CLASS: &str = "EPA001";

/// One loop's values.
struct Coil {
    key: String,
    name: String,
    level: ElementId,
    system: String,
    mounting: String,
    length: f64,
    area: f64,
    spacing: f64,
    output: f64,
}

fn coils(model: &Model) -> Vec<Coil> {
    let design = creabim_geom::heatplan::design_of(model);
    let mut out = vec![];
    for x in &design.rooms {
        let Some(ElementKind::Room(r)) = model.get(x.id).map(|e| &e.kind) else {
            continue;
        };
        // what it is and how it is laid, from the floor's build-up
        let (system, mounting) = match &x.floor {
            Some(f) => (
                match &f.board {
                    Some(b) => format!("teplovodné podlahové vykurovanie, {b}"),
                    None => "teplovodné podlahové vykurovanie".to_string(),
                },
                match &f.board {
                    Some(_) => format!("rúry na systémovej doske, v potere: {}", f.screed),
                    None => format!("rúry v potere: {}", f.screed),
                },
            ),
            None => (
                "teplovodné podlahové vykurovanie".to_string(),
                String::new(),
            ),
        };
        let room = format!("{} {}", x.number, x.name).trim().to_string();
        if x.on {
            for (k, p) in x.parts.iter().enumerate() {
                out.push(Coil {
                    key: format!("creabim:ufh-coil:{}:{k}", x.id.0),
                    name: format!("Podlahové vykurovanie – okruh {}/{}", room, k + 1),
                    level: r.level,
                    system: system.clone(),
                    mounting: mounting.clone(),
                    length: p.length,
                    area: p.area,
                    spacing: p.spacing,
                    output: p.covered,
                });
            }
        }
        if let Some(sp) = &x.spiral {
            out.push(Coil {
                key: format!("creabim:ufh-coil:{}:return", x.id.0),
                name: format!("Podlahové vykurovanie – slučka zo spiatočky, {room}"),
                level: r.level,
                system: system.clone(),
                mounting: mounting.clone(),
                length: sp.length,
                // a loop sized to the loss heats its pipe's length by the
                // spacing; a spiral the room's field
                area: sp.pass.map_or(x.area, |p| p.length * sp.spacing),
                spacing: sp.spacing,
                output: sp.output_w,
            });
        }
    }
    out
}

/// Each loop written, in its storey, with its class's values; what goes
/// in each storey and the class's members.
pub(super) fn write(
    c: &mut Ctx,
    model: &Model,
    storeys: &HashMap<ElementId, (Ref, Ref)>,
) -> Vec<(ElementId, Ref, Vec<Filled>)> {
    let Some(class) = dss::class(CLASS) else {
        return vec![];
    };
    let mut out = vec![];
    for k in coils(model) {
        let Some(&(_, spl)) = storeys.get(&k.level) else {
            continue;
        };
        let pl = c.local_placement(Some(spl), DVec3::ZERO, None);
        let id = creabim_geom::ufhpipes::id_of(&k.key);
        let r = c.w.add(
            "IFCSPACEHEATER",
            format!(
                "{},$,{},{},$,{pl},$,$,.NOTDEFINED.",
                string(&id.ifc_guid()),
                string(&k.name),
                string("podlahové vykurovanie")
            ),
        );
        let value = |name: &str| -> Option<(Value, Source)> {
            Some(match name {
                "druh systému" => (Value::Text(k.system.clone()), Source::Model),
                "dĺžka" => (Value::Num(round(k.length, 1)), Source::Calc),
                "plocha slučiek a okruhov" => (Value::Num(round(k.area, 2)), Source::Calc),
                "rozteč" => (Value::Num(round(k.spacing * 1000.0, 0)), Source::Calc),
                "vykurovací výkon" | "menovitý výkon" => {
                    (Value::Num(round(k.output, 0)), Source::Calc)
                }
                "spôsob montáže" if !k.mounting.is_empty() => {
                    (Value::Text(k.mounting.clone()), Source::Model)
                }
                _ => return None,
            })
        };
        let props: Vec<Filled> = class
            .props
            .iter()
            .filter_map(|i| dss::prop(*i))
            .map(|p| Filled {
                prop: p,
                value: value(p.name),
                required: class.permit.contains(&p.index),
            })
            .collect();
        out.push((k.level, r, props));
    }
    out
}

fn round(v: f64, d: i32) -> f64 {
    let f = 10f64.powi(d);
    (v * f).round() / f
}
