//! Bricked-up openings (domurovky) in a renovation's new state (George
//! 2026-12-14: "pri vybúraní otvoru (dverí, okna, otvoru, niky atď.) sa
//! musí v novom stave objaviť červeným to, že sa to miesto domurovalo,
//! čiže materiál steny, len červeným").
//!
//! A door, window, hole or niche taken down in a wall that stays leaves its
//! place walled up. The new state draws that wall whole (see
//! [`creabim_core::reno::staged`]), its own hatch through the place; this
//! module washes the place red over it, as new work is, with the joints to
//! the old masonry in red: in plans, in sections where the cut passes
//! through it, and in sections and elevations where its face is seen.
//! What a new opening in the same wall takes again is not walled up.

use crate::plan::{Pen, PlanItem};
use crate::scene::SceneItem;
use crate::section::SectionFrame;
use crate::wall::Cut;
use creabim_core::reno::{self, Reno};
use creabim_core::{ElementId, ElementKind, Model, OpeningKind, Wall};
use glam::{DVec2, DVec3, Vec3};

/// One walled-up opening: its wall, the rectangles of the wall's face it
/// fills (`u` along the wall, `v` up from its base) and how far across the
/// wall it goes (the wall's left positive: all of it, or a niche's depth).
#[derive(Clone, Debug)]
pub struct Infill {
    pub opening: ElementId,
    pub wall: ElementId,
    /// The opening as it was, before anything new took part of it.
    pub was: Cut,
    /// A door or window: a plan draws it as cut wherever its sill and head.
    pub joinery: bool,
    pub rects: Vec<Cut>,
    pub across: (f64, f64),
}

/// `a` less `b`: what of rectangle `a` is outside `b`, as up to four
/// rectangles.
fn less(a: Cut, b: &Cut) -> Vec<Cut> {
    let (u0, u1) = (b.u0.max(a.u0), b.u1.min(a.u1));
    let (v0, v1) = (b.v0.max(a.v0), b.v1.min(a.v1));
    if u1 <= u0 + 1e-9 || v1 <= v0 + 1e-9 {
        return vec![a];
    }
    [
        Cut { u1: u0, ..a },
        Cut { u0: u1, ..a },
        Cut {
            u0,
            u1,
            v1: v0,
            ..a
        },
        Cut {
            u0,
            u1,
            v0: v1,
            ..a
        },
    ]
    .into_iter()
    .filter(|c| c.u1 > c.u0 + 1e-9 && c.v1 > c.v0 + 1e-9)
    .collect()
}

/// Every opening taken down in a straight wall that stays, with what of
/// it is walled up. `model` is the whole model, the demolished openings in
/// it.
pub fn infills(model: &Model) -> Vec<Infill> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if reno::state(e) != Reno::Demolished {
            continue;
        }
        let Some(host) = model.get(o.host) else {
            continue;
        };
        let ElementKind::Wall(w) = &host.kind else {
            continue;
        };
        if reno::state(host) != Reno::Existing || w.is_arc() || w.curtain.is_some() {
            continue;
        }
        let Some(was) = Cut::of(o, w) else { continue };
        let t = w.thickness / 2.0;
        let across = o.niche_span(w).unwrap_or((-t, t));
        // what the new state cuts in the same wall again
        let mut rects = vec![was];
        for oid in model.dependents(host.id) {
            let Some(other) = model.get(oid) else {
                continue;
            };
            let ElementKind::Opening(n) = &other.kind else {
                continue;
            };
            if oid == e.id || reno::state(other) == Reno::Demolished {
                continue;
            }
            if let Some(c) = Cut::of(n, w) {
                rects = rects.iter().flat_map(|r| less(*r, &c)).collect();
            }
        }
        if rects.is_empty() {
            continue;
        }
        out.push(Infill {
            opening: e.id,
            wall: host.id,
            was,
            joinery: matches!(o.kind, OpeningKind::Window | OpeningKind::Door),
            rects,
            across,
        });
    }
    out.sort_by_key(|i| i.opening);
    out
}

/// [`infills`] in walls `items` draws: none where a view leaves the wall
/// out (a structural section without partitions, a hidden category).
pub fn drawn(model: &Model, items: &[PlanItem]) -> Vec<Infill> {
    let mut all = infills(model);
    if all.is_empty() {
        return all;
    }
    let walls: std::collections::HashSet<ElementId> = all.iter().map(|i| i.wall).collect();
    let shown: std::collections::HashSet<ElementId> = items
        .iter()
        .map(|it| it.id())
        .filter(|id| walls.contains(id))
        .collect();
    all.retain(|i| shown.contains(&i.wall));
    all
}

fn wall_of(model: &Model, id: ElementId) -> Option<&Wall> {
    match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Wall(w)) => Some(w),
        _ => None,
    }
}

/// A thin red joint on paper, mm.
fn joint() -> f64 {
    crate::paper::pen_stroke(Pen::Projection).width.max(0.18) + 0.07
}

fn red_ring(id: ElementId, points: &[DVec2], out: &mut Vec<PlanItem>) {
    out.push(PlanItem::Tint {
        id,
        points: points.to_vec(),
        rgb: reno::NEW,
    });
    let mut ring = points.to_vec();
    ring.push(points[0]);
    out.push(PlanItem::Curve {
        id,
        points: ring,
        rgb: reno::NEW,
        dashed: false,
        width: joint(),
    });
}

/// The walled-up places a plan of `level` cut at `cut_height` shows: each
/// washed red over the wall's hatch, outlined red (the wall's faces drawn
/// over again in red there, the joints to the old wall across it). Drawn
/// with the wall's id, so a click on one picks the wall.
pub fn plan_items(
    model: &Model,
    infills: &[Infill],
    level: ElementId,
    cut_height: f64,
) -> Vec<PlanItem> {
    let mut out = vec![];
    for i in infills {
        let Some(w) = wall_of(model, i.wall) else {
            continue;
        };
        let Some(rise) = crate::plan::wall_rise(model, w, level, cut_height) else {
            continue;
        };
        let cut_v = cut_height + rise - w.base_offset;
        if cut_v <= 0.0 || cut_v >= crate::plan::wall_top_height(model, w) {
            continue;
        }
        // a door or window was drawn as cut, its sill over the cut plane
        // or its head under it: so is its walling up
        let cut_v = if i.joinery && !(cut_v > i.was.v0 && cut_v < i.was.v1) {
            (i.was.v0 + i.was.v1) / 2.0
        } else {
            cut_v
        };
        let (d, n) = (w.direction(), w.direction().perp());
        let at = |u: f64, s: f64| w.start + d * u + n * s;
        let (s0, s1) = i.across;
        for r in i.rects.iter().filter(|r| cut_v > r.v0 && cut_v < r.v1) {
            red_ring(
                i.wall,
                &[at(r.u0, s0), at(r.u1, s0), at(r.u1, s1), at(r.u0, s1)],
                &mut out,
            );
        }
    }
    out
}

/// The walled-up places a section or elevation along `start` → `end`
/// shows, drawn from `stretches` (from, to along the line, and how far
/// aside its plane stands) as the section is: where the cut passes through
/// one, its cut red; where one's face is seen within `depth` and nothing in
/// `scene` stands in front of it, its face red.
#[allow(clippy::too_many_arguments)]
pub fn section_items(
    model: &Model,
    infills: &[Infill],
    scene: &[&SceneItem],
    start: DVec2,
    end: DVec2,
    depth: f64,
    cut: bool,
    stretches: &[(f64, f64, f64)],
) -> Vec<PlanItem> {
    let mut out = vec![];
    if infills.is_empty() {
        return out;
    }
    let base = SectionFrame::new(start, end, depth);
    for &(from, to, aside) in stretches {
        let frame = SectionFrame {
            origin: base.origin + base.look * aside,
            ..base
        };
        for i in infills {
            let Some(w) = wall_of(model, i.wall) else {
                continue;
            };
            let z0 = creabim_core::walls::base_z(model, w);
            let (d, n) = (w.direction(), w.direction().perp());
            let at = |u: f64, s: f64| w.start + d * u + n * s;
            let (s0, s1) = i.across;
            for r in &i.rects {
                let quad = [at(r.u0, s0), at(r.u1, s0), at(r.u1, s1), at(r.u0, s1)];
                let ahead = |p: DVec2| (p - frame.origin).dot(frame.look);
                let along = |p: DVec2| (p - frame.origin).dot(frame.along);
                let (lo, hi) = (z0 + r.v0, z0 + r.v1);
                // the cut through it: where the quad's edges cross the plane
                let mut xs = vec![];
                for k in 0..4 {
                    let (a, b) = (quad[k], quad[(k + 1) % 4]);
                    let (da, db) = (ahead(a), ahead(b));
                    if (da <= 0.0) != (db <= 0.0) {
                        let t = da / (da - db);
                        xs.push(along(a.lerp(b, t)));
                    }
                }
                if cut && xs.len() >= 2 {
                    let x0 = xs.iter().copied().fold(f64::MAX, f64::min).max(from);
                    let x1 = xs.iter().copied().fold(f64::MIN, f64::max).min(to);
                    if x1 > x0 + 1e-6 {
                        red_ring(
                            i.wall,
                            &[
                                DVec2::new(x0, lo),
                                DVec2::new(x1, lo),
                                DVec2::new(x1, hi),
                                DVec2::new(x0, hi),
                            ],
                            &mut out,
                        );
                    }
                    continue;
                }
                // its face to the viewer, seen
                let facing = n.dot(frame.look);
                if facing.abs() < 0.05 {
                    continue;
                }
                let s = if facing < 0.0 { s1 } else { s0 };
                let (a, b) = (at(r.u0, s), at(r.u1, s));
                let (da, db) = (ahead(a), ahead(b));
                let near = if cut { 0.0 } else { -1e-6 };
                if da.min(db) < near || da.max(db) > depth {
                    continue;
                }
                let (xa, xb) = (along(a), along(b));
                let (x0, x1) = (xa.min(xb).max(from), xa.max(xb).min(to));
                if x1 <= x0 + 1e-6 {
                    continue;
                }
                // in front of it nothing but air: a ray from its middle
                // back to the viewer's plane meets nothing
                let mid = at((r.u0 + r.u1) / 2.0, s) - frame.look * 0.005;
                let o = Vec3::new(mid.x as f32, mid.y as f32, ((lo + hi) / 2.0) as f32);
                let dir = (-DVec3::new(frame.look.x, frame.look.y, 0.0)).as_vec3();
                let reach = ahead(mid) as f32;
                if blocked(scene, i.wall, o, dir, reach) {
                    continue;
                }
                red_ring(
                    i.wall,
                    &[
                        DVec2::new(x0, lo),
                        DVec2::new(x1, lo),
                        DVec2::new(x1, hi),
                        DVec2::new(x0, hi),
                    ],
                    &mut out,
                );
            }
        }
    }
    out
}

/// Does a ray from `o` along `dir` meet anything in `scene` but `wall`
/// before `reach`?
fn blocked(scene: &[&SceneItem], wall: ElementId, o: Vec3, dir: Vec3, reach: f32) -> bool {
    scene.iter().filter(|it| it.id != wall).any(|it| {
        let p = &it.mesh.positions;
        it.mesh.indices.chunks(3).any(|idx| {
            crate::pick::ray_triangle(
                o,
                dir,
                Vec3::from(p[idx[0] as usize]),
                Vec3::from(p[idx[1] as usize]),
                Vec3::from(p[idx[2] as usize]),
            )
            .is_some_and(|t| t < reach)
        })
    })
}

/// A wall's layers across it (the wall's left positive), each with its
/// material and, for a layered wall, which layer it is; an air gap
/// without a material left out.
type WallBand = (
    f64,
    f64,
    Option<ElementId>,
    Option<(usize, creabim_core::LayerFunction)>,
);

fn wall_bands(model: &Model, wall: ElementId) -> Vec<WallBand> {
    let Some(e) = model.get(wall) else {
        return vec![];
    };
    let ElementKind::Wall(w) = &e.kind else {
        return vec![];
    };
    match creabim_core::assembly_of(model, e) {
        Some((_, a)) if !a.layers.is_empty() => creabim_core::assembly::wall_bands(a, w)
            .into_iter()
            .filter(|b| b.function != creabim_core::LayerFunction::AirGap || b.material.is_some())
            .map(|b| (b.s0, b.s1, b.material, Some((b.index, b.function))))
            .collect(),
        _ => {
            let t = w.thickness / 2.0;
            vec![(
                -t,
                t,
                creabim_core::material_of(model, e).map(|(m, _)| m.id),
                None,
            )]
        }
    }
}

/// Take-off lines of a place in wall `wall` taken by `rects` across
/// `across`: a line for each of the wall's layers it takes, its face area
/// and volume, as `category`, for `element`.
fn place_lines(
    model: &Model,
    element: ElementId,
    wall: ElementId,
    rects: &[Cut],
    across: (f64, f64),
    category: &'static str,
) -> Vec<creabim_core::takeoff::Line> {
    use creabim_core::takeoff::{Line, Quantity};
    let Some(w) = wall_of(model, wall) else {
        return vec![];
    };
    let area: f64 = rects.iter().map(|r| (r.u1 - r.u0) * (r.v1 - r.v0)).sum();
    if area <= 1e-9 {
        return vec![];
    }
    wall_bands(model, wall)
        .into_iter()
        .filter_map(|(s0, s1, material, layer)| {
            let t = s1.min(across.1) - s0.max(across.0);
            (t > 1e-6).then_some(Line {
                element,
                category,
                level: Some(w.level),
                material,
                layer,
                thickness: t,
                quantity: Quantity {
                    area,
                    volume: area * t,
                    length: 0.0,
                    count: 1,
                },
                perimeter: 0.0,
                label: None,
            })
        })
        .collect()
}

/// A renovation's take-off lines that are not elements of their own
/// (George 2026-12-14): the holes cut in walls that stay for new doors,
/// windows and openings (demolition, what an old opening had open not
/// counted again), and the openings taken down walled up, each a line for
/// every layer of the wall it takes, in the wall's materials. None in a
/// project that is not a renovation.
pub fn takeoff_lines(model: &Model) -> Vec<creabim_core::takeoff::Line> {
    let mut out = vec![];
    if !reno::in_use(model) {
        return out;
    }
    for i in infills(model) {
        out.extend(place_lines(
            model,
            i.opening,
            i.wall,
            &i.rects,
            i.across,
            reno::WALLED_UP,
        ));
    }
    for id in reno::new_holes(model) {
        let Some(ElementKind::Opening(o)) = model.get(id).map(|e| &e.kind) else {
            continue;
        };
        let Some(host) = model.get(o.host) else {
            continue;
        };
        let ElementKind::Wall(w) = &host.kind else {
            continue;
        };
        if reno::state(host) != Reno::Existing || w.curtain.is_some() {
            continue;
        }
        let Some(c) = Cut::of(o, w) else { continue };
        // what an opening taken down had open already
        let mut rects = vec![c];
        for oid in model.dependents(host.id) {
            let Some(old) = model.get(oid) else { continue };
            let ElementKind::Opening(x) = &old.kind else {
                continue;
            };
            if reno::state(old) != Reno::Demolished || x.is_niche() {
                continue;
            }
            if let Some(oc) = Cut::of(x, w) {
                rects = rects.iter().flat_map(|r| less(*r, &oc)).collect();
            }
        }
        let t = w.thickness / 2.0;
        let across = o.niche_span(w).unwrap_or((-t, t));
        out.extend(place_lines(
            model,
            id,
            o.host,
            &rects,
            across,
            reno::OPENINGS_CUT,
        ));
    }
    out
}
