//! A water service pipe laid in the ground, checked against the water
//! company's conditions (TP BVS, a.s., "Technické podmienky pripojenia
//! nehnuteľnosti na verejný vodovod…", platné od 01.07.2025, George
//! 2026-11-28: "toto používajú všade"; STN 75 5411 was not to hand):
//!
//! - čl. VI.2i: laid frost-free, at least 0,80 m under the ground, else
//!   insulated against frost; measured here from the ground to the pipe's
//!   top, where the ground's terrain is drawn over it and no ground floor
//!   slab covers it;
//! - čl. VI.2g: a fall of more than 3 ‰ (a 10 m pipe at least 3 cm),
//!   rising towards the meter where it can; the runs that go up or down
//!   steeply (into the house, into the shaft) are left out.
//!
//! The pipes checked are those of a type laid in the ground
//! ([`crate::pipe_types::PipeType::in_ground`]). TP BVS holds for the
//! service connection only, the public main to the meter (George
//! 2026-11-29); behind the meter, the site pipe to the house is checked
//! for the frost-free depth alone ([`crate::servicepart`]).

use crate::pipe_types;
use creabim_core::mep::Pipe;
use creabim_core::routecheck::{Clash, Problem};
use creabim_core::site::SiteForm;
use creabim_core::{ElementKind, Model};
use glam::{DVec2, DVec3};

/// The least depth of a service pipe under the ground, m (TP BVS čl.
/// VI.2i).
pub const LEAST_DEPTH: f64 = 0.80;
/// The least fall of a service pipe (TP BVS čl. VI.2g: "Imin ˃ 3 ‰").
pub const LEAST_FALL: f64 = 0.003;
/// A run steeper than this is going into the house or a shaft, not laid
/// along the trench.
const STEEP: f64 = 0.5;
/// How often along a run the depth is looked at, m.
const STEP: f64 = 0.25;

fn elev(model: &Model, level: creabim_core::ElementId) -> f64 {
    model.level(level).map_or(0.0, |l| l.elevation)
}

/// The ground's height at `p`, absolute: the highest drawn terrain over
/// it; none where no terrain is drawn.
pub fn ground(model: &Model, p: DVec2) -> Option<f64> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => match &s.form {
                SiteForm::Terrain { boundary, .. }
                    if creabim_core::polygon::contains(boundary, p) =>
                {
                    Some(elev(model, s.level) + s.ground_at(p))
                }
                _ => None,
            },
            _ => None,
        })
        .reduce(f64::max)
}

/// Whether a slab's outline covers `p`, the pipe at height `z` under it
/// or above its top: under the house it is out of the frost, and over
/// the floor it is in the house, not in the ground (George 2026-12-01:
/// his service pipe going on above the floor of the technical room to
/// the meter was taken for one 0,66 m above the ground).
fn under_slab(model: &Model, p: DVec2, z: f64) -> bool {
    model.iter().any(|e| match &e.kind {
        ElementKind::Slab(s) => {
            let top = s.top(elev(model, s.level));
            creabim_core::polygon::contains(&s.outline(), p)
                && (top > z || z >= top - 1e-6 && ground(model, p).is_none_or(|g| z > g))
        }
        _ => false,
    })
}

/// Where the service pipes are too shallow or too flat.
pub fn check(model: &Model) -> Vec<Clash> {
    let mut out = vec![];
    let parts = crate::servicepart::parts(model);
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if !pipe_types::by_id(&p.pipe_type).is_some_and(|t| t.in_ground) {
            continue;
        }
        let z0 = elev(model, p.level);
        let (a, b) = (p.start + DVec3::Z * z0, p.end + DVec3::Z * z0);
        let run = a.truncate().distance(b.truncate());
        let rise = (b.z - a.z).abs();
        if run < 1e-3 || rise / run > STEEP {
            continue;
        }
        // wholly in the house (under its floor or over it): not laid in
        // the ground
        if under_slab(model, a.truncate(), a.z) && under_slab(model, b.truncate(), b.z) {
            continue;
        }
        let connection = parts.get(&e.id).copied() != Some(crate::servicepart::ServicePart::Site);
        // 1) the fall, the service connection's only
        let fall = rise / run;
        if connection && fall < LEAST_FALL - 1e-9 {
            out.push(Clash {
                pipe: e.id,
                problem: Problem::ServiceFall {
                    fall,
                    least: LEAST_FALL,
                },
                at: a.lerp(b, 0.5),
            });
        }
        // 2) the depth: the shallowest place out in the ground
        let top = |q: DVec3| q.z + reach(p);
        let n = (run / STEP).ceil().max(1.0) as usize;
        let shallow = (0..=n)
            .map(|i| a.lerp(b, i as f64 / n as f64))
            .filter(|q| !under_slab(model, q.truncate(), q.z))
            .filter_map(|q| ground(model, q.truncate()).map(|g| (q, g - top(q))))
            .min_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((q, depth)) = shallow {
            if depth < LEAST_DEPTH - 1e-6 {
                out.push(Clash {
                    pipe: e.id,
                    problem: Problem::ServiceDepth {
                        depth,
                        least: LEAST_DEPTH,
                        connection,
                    },
                    at: q,
                });
            }
        }
    }
    out
}

/// Half the pipe's outside and its insulation, m.
fn reach(p: &Pipe) -> f64 {
    creabim_core::routecheck::reach(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Element, Level, Site, Transaction};

    fn model(a: [f64; 3], b: [f64; 3]) -> Model {
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        // the ground 0,15 under ±0,000, flat
        let terrain = Element::new(
            "terrain",
            ElementKind::Site(Site {
                level: l,
                form: SiteForm::Terrain {
                    boundary: vec![
                        DVec2::new(-20.0, -20.0),
                        DVec2::new(20.0, -20.0),
                        DVec2::new(20.0, 20.0),
                        DVec2::new(-20.0, 20.0),
                    ],
                    top: -0.15,
                    thickness: 1.0,
                    points: vec![],
                    contour: 0.0,
                },
                material: None,
            }),
        );
        let pipe = Element::new(
            "service",
            ElementKind::Pipe(Pipe {
                level: l,
                system: "SV".into(),
                start: DVec3::from_array(a),
                end: DVec3::from_array(b),
                pipe_type: "PE100V".into(),
                nominal_mm: 32.0,
                outer_mm: 32.0,
                inner_mm: 26.0,
                height_mm: None,
                insulation_mm: 0.0,
                insulation_set: true,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        );
        Transaction::new("t")
            .insert(lv)
            .insert(terrain)
            .insert(pipe)
            .apply(&mut m)
            .unwrap();
        m
    }

    #[test]
    fn a_service_pipe_deep_enough_and_falling_is_fine() {
        // 10 m falling 5 cm, its top 1,0 under the ground and deeper
        let m = model([0.0, 0.0, -1.134], [10.0, 0.0, -1.184]);
        assert!(check(&m).is_empty(), "{:?}", check(&m));
    }

    #[test]
    fn a_shallow_flat_service_pipe_is_found() {
        // level, its top 0,15 + 0,6 - 0,016... = 0,634 under the ground
        let m = model([0.0, 0.0, -0.8], [10.0, 0.0, -0.8]);
        let c = check(&m);
        assert_eq!(c.len(), 2, "{c:?}");
        assert!(matches!(c[0].problem, Problem::ServiceFall { fall, .. } if fall == 0.0));
        let Problem::ServiceDepth { depth, .. } = c[1].problem else {
            panic!("{c:?}")
        };
        assert!((depth - 0.634).abs() < 1e-9, "{depth}");
    }

    #[test]
    fn a_service_pipe_over_the_house_floor_is_not_in_the_ground() {
        // in the house: up through the floor, then on above it to the
        // meter (George's technical room)
        let mut m = model([2.0, 0.0, 0.5], [2.2, 0.0, 0.5]);
        let l = m.levels().next().unwrap().0.id;
        let floor = Element::new(
            "floor",
            ElementKind::Slab(creabim_core::Slab::new(
                l,
                vec![
                    DVec2::new(1.0, -1.0),
                    DVec2::new(5.0, -1.0),
                    DVec2::new(5.0, 1.0),
                    DVec2::new(1.0, 1.0),
                ],
                0.35,
            )),
        );
        Transaction::new("t").insert(floor).apply(&mut m).unwrap();
        assert!(check(&m).is_empty(), "{:?}", check(&m));
    }
}
