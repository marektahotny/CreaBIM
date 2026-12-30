//! Hard landscape set into the ground (George 2026-12-04: "spevnene plochy
//! by sa mali pekne zacistit s terenom"): each paved area takes its place
//! out of the terrain and out of a pit's back-fill, from its underside up,
//! so a section shows the ground stopping at the area's layers and no
//! terrain line running through it. The ground under the area stays.

use crate::scene::{boolean_mesh, closed_volume, mesh_key, slab_mesh_with_holes, SceneItem};
use crate::TriMesh;
use creabim_core::site::{Site, SiteForm};
use creabim_core::{members, BoolOp, ElementId, ElementKind, Model};
use glam::DVec3;

fn mesh_box(m: &TriMesh) -> Option<(DVec3, DVec3)> {
    m.bounds().map(|(a, b)| (a.as_dvec3(), b.as_dvec3()))
}

fn overlap(a: (DVec3, DVec3), b: (DVec3, DVec3)) -> bool {
    a.0.x < b.1.x
        && b.0.x < a.1.x
        && a.0.y < b.1.y
        && b.0.y < a.1.y
        && a.0.z < b.1.z
        && b.0.z < a.1.z
}

/// Is `id` ground an area is set into: the terrain or a pit's back-fill.
fn is_ground(model: &Model, id: ElementId) -> bool {
    matches!(model.get(id).map(|e| &e.kind),
        Some(ElementKind::Site(s)) if matches!(s.form, SiteForm::Terrain { .. } | SiteForm::Earthwork { .. }))
}

/// The hard landscape areas: (outline, holes, underside z).
#[allow(clippy::type_complexity)]
fn areas(model: &Model) -> Vec<(Vec<glam::DVec2>, Vec<Vec<glam::DVec2>>, f64)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(Site {
                level,
                form:
                    SiteForm::Area {
                        boundary,
                        holes,
                        top,
                        thickness,
                        ..
                    },
                ..
            }) if boundary.len() >= 3 && *thickness > 0.0 => Some((
                boundary.clone(),
                holes.clone(),
                members::elevation(model, *level) + top - thickness,
            )),
            _ => None,
        })
        .collect()
}

thread_local! {
    static CACHE: std::cell::RefCell<std::collections::HashMap<u64, TriMesh>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Cut every area's place out of the ground's items in `items`.
pub fn apply(model: &Model, items: &mut [SceneItem]) {
    let areas = areas(model);
    if areas.is_empty() {
        return;
    }
    for it in items.iter_mut() {
        if it.ghost || it.mesh.is_empty() || !is_ground(model, it.id) {
            continue;
        }
        let Some(gb) = mesh_box(&it.mesh) else {
            continue;
        };
        // each area's prism from its underside to past the ground's top
        let cutters: Vec<TriMesh> = areas
            .iter()
            .filter(|(_, _, z)| *z < gb.1.z)
            .map(|(b, h, z)| {
                let top = gb.1.z + 0.2;
                slab_mesh_with_holes(b, h, top, top - z)
            })
            .filter(|c| mesh_box(c).is_some_and(|cb| overlap(cb, gb)))
            .collect();
        if cutters.is_empty() {
            continue;
        }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        mesh_key(&it.mesh).hash(&mut h);
        for c in &cutters {
            mesh_key(c).hash(&mut h);
        }
        let key = h.finish();
        if let Some(m) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
            it.mesh = m;
            continue;
        }
        let mut m = it.mesh.clone();
        for c in &cutters {
            let v0 = closed_volume(&m);
            let cut = boolean_mesh(&m, c, BoolOp::Difference);
            let v1 = closed_volume(&cut);
            // a cut that came out broken (more, or nothing left) is left
            // undone
            if v1 > 1e-6 && v1 <= v0 + 1e-6 {
                m = cut;
            }
        }
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() > 64 {
                c.clear();
            }
            c.insert(key, m.clone());
        });
        it.mesh = m;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::paving::AreaLayer;
    use creabim_core::Element;
    use glam::DVec2;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
        vec![
            DVec2::new(x0, y0),
            DVec2::new(x1, y0),
            DVec2::new(x1, y1),
            DVec2::new(x0, y1),
        ]
    }

    #[test]
    fn a_paved_area_takes_its_place_out_of_sloping_ground() {
        let lv = Element::new(
            "1.NP",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = lv.id;
        // ground rising 0,4 m across 10 m
        let ground_el = Element::new(
            "Terén",
            ElementKind::Site(Site {
                level,
                material: None,
                form: SiteForm::Terrain {
                    boundary: rect(0.0, 0.0, 10.0, 10.0),
                    top: 0.0,
                    thickness: 1.0,
                    points: vec![
                        DVec3::new(0.0, 0.0, -0.2),
                        DVec3::new(10.0, 0.0, 0.2),
                        DVec3::new(10.0, 10.0, 0.2),
                        DVec3::new(0.0, 10.0, -0.2),
                    ],
                    contour: 0.0,
                },
            }),
        );
        let ground = ground_el.id;
        let layers = |t: &[f64]| {
            t.iter()
                .map(|t| AreaLayer {
                    name: "Base: crushed aggregate 0/16 mm".into(),
                    thickness: *t,
                    material: None,
                })
                .collect::<Vec<_>>()
        };
        let area = Element::new(
            "Dlažba",
            ElementKind::Site(Site {
                level,
                material: None,
                form: SiteForm::Area {
                    boundary: rect(2.0, 2.0, 8.0, 8.0),
                    holes: vec![],
                    top: 0.05,
                    thickness: 0.32,
                    pattern: Default::default(),
                    layers: layers(&[0.08, 0.04, 0.2]),
                    buildup: String::new(),
                    road: None,
                    on_plot: Default::default(),
                },
            }),
        );
        let m = Model::from_elements([lv, ground_el, area]).unwrap();
        let scene = crate::scene::build_scene(&m);
        let g: Vec<&SceneItem> = scene.iter().filter(|i| i.id == ground).collect();
        assert_eq!(g.len(), 1);
        // no ground left inside the area above its underside (-0,27)
        let inside =
            |p: &[f32; 3]| p[0] > 2.01 && p[0] < 7.99 && p[1] > 2.01 && p[1] < 7.99 && p[2] > -0.26;
        assert!(!g[0].mesh.positions.iter().any(inside));
        // the ground under it stays: a corner at the underside
        assert!(g[0]
            .mesh
            .positions
            .iter()
            .any(|p| (p[2] as f64 + 0.27).abs() < 1e-3));
        // the area's three layers, each its own piece
        let a: Vec<&SceneItem> = scene
            .iter()
            .filter(|i| i.layer.is_some() && i.id != ground)
            .collect();
        assert_eq!(a.len(), 3);
    }
}
