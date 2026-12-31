//! Dimensions and tags: where they sit in a view's drawing, what they
//! read, and the linework they are drawn with. Both follow their hosts,
//! because their positions are worked out from the model every time.

use crate::annotation::{end_marks, measure, runs_past, Annotation, Ends, Shape, TextLook};
use crate::plan::PlanItem;
use crate::section::{AxoFrame, SectionFrame};
use creabim_core::{
    DimensionKind, Element, ElementId, ElementKind, HostPoint, Model, Note, OpeningKind, RoomField,
    TagShape, Terminator, View, ViewKind, Wall,
};
use glam::{DAffine3, DMat3, DVec2, DVec3};

/// Maps world points into a view's drawing coordinates.
pub enum Projector {
    Plan,
    Section(SectionFrame),
    Axo(AxoFrame),
}

impl Projector {
    pub fn of(model: &Model, view: &View) -> Option<Self> {
        Some(match view.kind {
            ViewKind::Plan { .. } => Projector::Plan,
            ViewKind::Section {
                start, end, depth, ..
            } => Projector::Section(SectionFrame::new(start, end, depth)),
            ViewKind::Axonometric { azimuth, altitude } => {
                Projector::Axo(AxoFrame::new(model, azimuth, altitude))
            }
            ViewKind::Schedule { .. } => return None,
        })
    }

    pub fn project(&self, p: DVec3) -> DVec2 {
        match self {
            Projector::Plan => p.truncate(),
            Projector::Section(f) => f.project(p).truncate(),
            Projector::Axo(f) => f.project(p).truncate(),
        }
    }
}

/// A wall's frame: a point `u` along it and `s` to its left.
fn on_wall(w: &Wall, u: f64, s: f64) -> DVec2 {
    w.place(u, s)
}

fn host_wall(model: &Model, id: ElementId) -> Option<(&Wall, f64)> {
    match &model.get(id)?.kind {
        ElementKind::Wall(w) => Some((w, 0.0)),
        ElementKind::Opening(o) => match &model.get(o.host)?.kind {
            ElementKind::Wall(w) => Some((w, o.offset)),
            _ => None,
        },
        _ => None,
    }
}

/// Where a dimension point sits in a view's drawing, if it can be drawn there.
pub fn resolve(model: &Model, view: &View, p: &HostPoint) -> Option<DVec2> {
    let Some(host) = p.host else {
        return Some(p.local);
    };
    match (&model.get(host)?.kind, &view.kind) {
        (ElementKind::Level(l), ViewKind::Section { .. }) => {
            Some(DVec2::new(p.local.x, l.elevation + p.local.y))
        }
        // on a stair's nosing: it follows the steps
        (ElementKind::Stair(s), ViewKind::Plan { .. }) if p.step.is_some() => {
            let k = p.step?;
            let lines = s.nosing_lines(s.rise(model));
            let n = lines.len() as u32;
            let i = if p.from_end {
                n.checked_sub(1 + k)?
            } else {
                k.min(n.checked_sub(1)?)
            };
            let [a, b] = lines.get(i as usize)?;
            Some(a.lerp(*b, p.local.x))
        }
        (ElementKind::Wall(_) | ElementKind::Opening(_), ViewKind::Plan { .. }) => {
            let (w, base) = host_wall(model, host)?;
            // a door's or window's far jamb is kept from that jamb, so a
            // dimension to it follows when it is made wider
            let u = match (&model.get(host)?.kind, p.from_end) {
                (ElementKind::Opening(o), true) => base + o.width + p.local.x,
                (_, true) => w.length() + p.local.x,
                (_, false) => base + p.local.x,
            };
            Some(on_wall(w, u, creabim_core::walls::across_of(model, w, p)))
        }
        // a plan's spot level on an element without its own axes (a roof,
        // the terrain, a stair) stays where it was put
        (_, ViewKind::Plan { .. }) if p.body.is_none() => Some(p.local),
        _ => {
            let body = p.body?;
            Some(
                Projector::of(model, view)?
                    .project(host_frame(model, host)?.transform_point3(body)),
            )
        }
    }
}

/// An element's own 3D axes in the model, for dimension points kept on it:
/// a mass's origin, turn and size; a slab's first corner and edge; a grid,
/// wall or guide's start and direction; a sketch's plane.
pub fn host_frame(model: &Model, id: ElementId) -> Option<DAffine3> {
    let elevation = |level: Option<ElementId>| {
        level
            .and_then(|l| model.level(l))
            .map_or(0.0, |l| l.elevation)
    };
    // axes along `x` (made level), across it and up, at `o`
    let along = |o: DVec3, x: DVec3| {
        let x = DVec3::new(x.x, x.y, 0.0)
            .try_normalize()
            .unwrap_or(DVec3::X);
        DAffine3::from_mat3_translation(DMat3::from_cols(x, DVec3::Z.cross(x), DVec3::Z), o)
    };
    Some(match &model.get(id)?.kind {
        ElementKind::Wall(w) => along(
            w.start.extend(elevation(Some(w.level)) + w.base_offset),
            (w.end - w.start).extend(0.0),
        ),
        ElementKind::Opening(o) => {
            let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
                return None;
            };
            let z = elevation(Some(w.level)) + w.base_offset + o.sill;
            along(
                on_wall(w, o.offset, 0.0).extend(z),
                (w.end - w.start).extend(0.0),
            )
        }
        // a beam's top along its axis, so a spot level on it follows it
        // up or down (a ring beam with its wall's top, George 2026-11-24)
        ElementKind::Beam(b) => along(b.start.extend(b.top(model)), (b.end - b.start).extend(0.0)),
        ElementKind::Slab(s) => {
            let a = *s.boundary.first()?;
            let b = s.boundary.get(1).copied().unwrap_or(a + DVec2::X);
            // with its top's offset, so a dimension follows it up or down
            along(
                a.extend(elevation(Some(s.level)) + s.top_offset),
                (b - a).extend(0.0),
            )
        }
        // a footing's top along its line (a pad's along its turn), so a
        // dimension to it in a section follows it when it is moved or set
        // deeper
        ElementKind::Footing(f) => match f.kind {
            creabim_core::footing::FootingKind::Strip => {
                let (a, b) = f.line(model);
                along(a.extend(f.top(model)), (b - a).extend(0.0))
            }
            _ => {
                let (c, turn) = f.place(model);
                along(
                    c.extend(f.top(model)),
                    DVec2::from_angle(turn.to_radians()).extend(0.0),
                )
            }
        },
        // a ceiling's underside along its outline's first edge, so a note
        // to it in a section follows it (George 2026-11-23)
        ElementKind::Ceiling(c) => {
            let o = c.outline(model)?;
            let a = *o.first()?;
            let b = o.get(1).copied().unwrap_or(a + DVec2::X);
            along(a.extend(c.span(model).0), (b - a).extend(0.0))
        }
        ElementKind::Grid(g) => along(g.start.extend(0.0), (g.end - g.start).extend(0.0)),
        // a column or an object (furniture, a fixture, equipment): its
        // position and turn, so dimensions to it follow it (PilonDesigner's
        // dimensions bound to every element)
        ElementKind::Column(c) => DAffine3::from_mat3_translation(
            DMat3::from_rotation_z(c.rotation.to_radians()),
            c.position.extend(elevation(Some(c.level)) + c.base_offset),
        ),
        ElementKind::Object(o) => DAffine3::from_mat3_translation(
            DMat3::from_rotation_z(o.rotation.to_radians()),
            o.position.extend(elevation(Some(o.level))),
        ),
        ElementKind::Guide(g) => along(g.a + DVec3::Z * elevation(g.level), g.b - g.a),
        // a building pit or levelled ground: along its outline's first edge
        ElementKind::Site(s) => {
            let w = creabim_core::earthworks::Work::of(model, s)?;
            let a = *w.outline.first()?;
            along(a.extend(w.z), (*w.outline.get(1)? - a).extend(0.0))
        }
        // a drafted point, or a drafted circle's centre: a dimension to it
        // follows it (George 2026-12-11)
        ElementKind::Detail(d)
            if matches!(
                d.kind,
                creabim_core::DetailKind::Point(_) | creabim_core::DetailKind::Circle(_)
            ) =>
        {
            let f = creabim_core::DrawingFrame::of(model, d.view)?;
            DAffine3::from_translation(f.to_model(*d.points.first()?))
        }
        // a pipe's axis: a dimension to it follows the pipe
        ElementKind::Pipe(p) => along(
            p.start + DVec3::Z * elevation(Some(p.level)),
            p.end - p.start,
        ),
        ElementKind::FreeMesh(m) => DAffine3::from_mat3_translation(
            DMat3::from_rotation_z(m.rotation.to_radians()) * m.scale,
            m.origin + DVec3::Z * elevation(m.level),
        ),
        ElementKind::Sketch(sk) => {
            let p = &sk.plane;
            DAffine3::from_mat3_translation(
                DMat3::from_cols(p.x, p.y, p.x.cross(p.y)),
                p.origin + DVec3::Z * elevation(sk.level),
            )
        }
        _ => return None,
    })
}

/// A drawing point of `view` back in the model: on the level in a plan, on
/// the cut plane in a section.
fn unproject(model: &Model, view: &View, at: DVec2) -> Option<DVec3> {
    Some(match view.kind {
        ViewKind::Plan { level, .. } => at.extend(model.level(level).map_or(0.0, |l| l.elevation)),
        ViewKind::Section {
            start, end, depth, ..
        } => {
            let f = SectionFrame::new(start, end, depth);
            (f.origin + f.along * at.x).extend(at.y)
        }
        _ => return None,
    })
}

/// How far from a line of a wall a dimension point put on the wall may be
/// and still be tied to it: what a click on a face can miss by.
const TOUCH: f64 = 0.02;

/// A dimension point attached to `host`, expressed in the host's frame so
/// it follows the host. `at` is a drawing point in `view`.
pub fn attach(model: &Model, view: &View, host: Option<ElementId>, at: DVec2) -> HostPoint {
    let attached = host.and_then(|h| match (&model.get(h)?.kind, &view.kind) {
        (ElementKind::Level(l), ViewKind::Section { .. }) => Some(HostPoint {
            host: Some(h),
            local: DVec2::new(at.x, at.y - l.elevation),
            from_end: false,
            body: None,
            step: None,
            across: None,
        }),
        (ElementKind::Wall(_) | ElementKind::Opening(_), ViewKind::Plan { .. }) => {
            let (w, base) = host_wall(model, h)?;
            let (u, s) = w.local(at);
            // tied to the line of the wall it touched (George 2026-12-08)
            let across = creabim_core::walls::line_at(model, w, s, TOUCH);
            // points nearer a wall's end are kept relative to the end, so
            // they follow it when the wall is lengthened; points nearer a
            // door's or window's far jamb, from that jamb
            let (from_end, end) = match &model.get(h)?.kind {
                ElementKind::Opening(o) => {
                    let far = u - base > o.width / 2.0;
                    (far, base + o.width)
                }
                _ => (u > w.length() / 2.0, w.length()),
            };
            Some(HostPoint {
                host: Some(h),
                local: DVec2::new(
                    if from_end { u - end } else { u - base },
                    across.map_or(s, |l| creabim_core::walls::offset_of(model, w, l)),
                ),
                from_end,
                body: None,
                step: None,
                across,
            })
        }
        (ElementKind::Level(_), _) => None,
        (ElementKind::Stair(s), ViewKind::Plan { .. }) => stair_point(model, h, s, at),
        _ => {
            let frame = host_frame(model, h)?;
            let world = unproject(model, view, at)?;
            Some(HostPoint {
                host: Some(h),
                local: at,
                from_end: false,
                body: Some(frame.inverse().transform_point3(world)),
                step: None,
                across: None,
            })
        }
    });
    attached.unwrap_or(HostPoint::free(at))
}

/// A plan point on one of a stair's nosings, kept on that nosing (from the
/// last when it is in the upper half), so a dimension to it follows the
/// steps (George 2026-11-24); none off every nosing.
fn stair_point(
    model: &Model,
    id: ElementId,
    s: &creabim_core::Stair,
    at: DVec2,
) -> Option<HostPoint> {
    let lines = s.nosing_lines(s.rise(model));
    let n = lines.len();
    let (i, t, d) = lines
        .iter()
        .enumerate()
        .map(|(i, [a, b])| {
            let ab = *b - *a;
            let t = ((at - *a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            (i, t, a.lerp(*b, t).distance(at))
        })
        .min_by(|x, y| x.2.total_cmp(&y.2))?;
    if d > 2e-3 {
        return None;
    }
    let from_end = n > 1 && i >= n / 2 + n % 2;
    Some(HostPoint {
        host: Some(id),
        local: DVec2::new(t, 0.0),
        from_end,
        body: None,
        step: Some(if from_end {
            (n - 1 - i) as u32
        } else {
            i as u32
        }),
        across: None,
    })
}

/// A dimension between two of a stair's nosing points set to `value`
/// (George 2026-11-24): across one nosing it sets the flight's width;
/// between two nosings, the going, which the norm then keeps its risers
/// to. None when the points are not on its nosings.
fn stair_driven(
    model: &Model,
    id: ElementId,
    ha: &HostPoint,
    hb: &HostPoint,
    now: f64,
    value: f64,
) -> Option<Result<creabim_core::Transaction, String>> {
    let e = model.get(id)?;
    let ElementKind::Stair(s) = &e.kind else {
        return None;
    };
    let n = s.nosing_lines(s.rise(model)).len() as u32;
    let index = |h: &HostPoint| {
        let k = h.step?;
        Some(if h.from_end { n.checked_sub(1 + k)? } else { k })
    };
    let (ia, ib) = (index(ha)?, index(hb)?);
    let mut st = s.clone();
    if ia == ib {
        let across = (ha.local.x - hb.local.x).abs();
        if across < 1e-3 {
            return Some(Err("Both ends are at one point of the stair.".into()));
        }
        st.width = (value / across).max(0.3);
        creabim_core::staircheck::keep_to_norm(
            model,
            &mut st,
            creabim_core::staircheck::Fit::Width,
        );
    } else {
        if now < 1e-6 {
            return None;
        }
        st.tread = (s.tread * value / now).clamp(0.1, 1.0);
        creabim_core::staircheck::keep_to_norm(
            model,
            &mut st,
            creabim_core::staircheck::Fit::Going,
        );
    }
    let mut after = e.clone();
    after.kind = ElementKind::Stair(st);
    Some(Ok(
        creabim_core::Transaction::new("Set dimension").replace(e.clone(), after)
    ))
}

/// The centre of an element's body, in world coordinates.
pub fn centre(model: &Model, id: ElementId) -> Option<DVec3> {
    let e = model.get(id)?;
    let elevation = |level: ElementId| model.level(level).map_or(0.0, |l| l.elevation);
    Some(match &e.kind {
        ElementKind::Wall(w) => on_wall(w, w.length() / 2.0, 0.0)
            .extend(elevation(w.level) + w.base_offset + w.height / 2.0),
        ElementKind::Opening(o) => {
            let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
                return None;
            };
            on_wall(w, o.offset + o.width / 2.0, 0.0)
                .extend(elevation(w.level) + w.base_offset + o.sill + o.height / 2.0)
        }
        ElementKind::Slab(s) => {
            let c = s.boundary.iter().copied().sum::<DVec2>() / s.boundary.len().max(1) as f64;
            c.extend(s.top(elevation(s.level)) - s.thickness / 2.0)
        }
        ElementKind::FreeMesh(m) => {
            let mesh = m.evaluated().mesh;
            let n = mesh.vertices.len().max(1) as f64;
            let c = mesh.vertices.iter().copied().sum::<DVec3>() / n;
            c + m.origin + DVec3::Z * m.level.map_or(0.0, elevation)
        }
        // furniture and fixtures: the middle of their parts
        ElementKind::Object(_) => {
            let mut pts = creabim_core::objects::model_parts(model, e)
                .into_iter()
                .flat_map(|(m, _)| m.vertices);
            let first = pts.next()?;
            let (lo, hi) = pts.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v)));
            (lo + hi) / 2.0
        }
        // a room: its point on its floor
        ElementKind::Room(r) => r.at.extend(elevation(r.level)),
        // a device on a pipe or duct: where it sits on its axis
        ElementKind::Valve(v) => {
            let ElementKind::Pipe(p) = &model.get(v.pipe)?.kind else {
                return None;
            };
            v.at(p) + DVec3::Z * elevation(p.level)
        }
        // a ceiling: the middle of its outline, on its underside
        ElementKind::Ceiling(c) => {
            let o = c.outline(model)?;
            let middle = o.iter().copied().sum::<DVec2>() / o.len().max(1) as f64;
            middle.extend(c.span(model).0)
        }
        // a dormer: the middle of its front, halfway up to its eaves (its
        // walls and roof are elements of their own)
        ElementKind::Dormer(d) => d.at.extend(elevation(d.level) + d.eave / 2.0),
        // a building pit or levelled ground: the middle of its outline
        ElementKind::Site(s) if creabim_core::earthworks::Work::of(model, s).is_some() => {
            let w = creabim_core::earthworks::Work::of(model, s)?;
            let c = w.outline.iter().copied().sum::<DVec2>() / w.outline.len().max(1) as f64;
            c.extend(w.z)
        }
        // columns, beams, roofs, stairs, railings, chimneys, pipes...: the
        // middle of their shape
        k if creabim_core::members::is_member(k) => {
            let (mesh, _) = crate::members::member_mesh(model, e)?;
            let (lo, hi) = mesh.bounds()?;
            ((lo + hi) / 2.0).as_dvec3()
        }
        // a hole through the floors: its middle in plan, at its foot
        ElementKind::Shaft(s) => s.centre().extend(s.span(model).0),
        _ => return None,
    })
}

/// What a material tag on `id` reads: its layers, one line each with
/// their thickness, outside to inside, or its one material's name.
pub fn material_text(model: &Model, id: ElementId) -> String {
    let Some(e) = model.get(id) else {
        return String::new();
    };
    let tag = |m: f64| creabim_core::write_number(model, creabim_core::NumberKind::Tags, None, m);
    if let Some((_, a)) = creabim_core::assembly_of(model, e) {
        if !a.layers.is_empty() {
            return a
                .layers
                .iter()
                .map(|l| {
                    let name = l
                        .material
                        .and_then(|m| model.get(m))
                        .map_or("(no material)".to_string(), |m| m.name.clone());
                    format!("{} {name}", tag(l.thickness))
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
    }
    creabim_core::material_of(model, e).map_or("(no material)".into(), |(m, _)| m.name.clone())
}

/// What a tag on `id` reads, and whether it sits in a circle (doors) or a box.
/// A door's hand as STN 01 3420 names it: "L" when its hinges are on the
/// left seen from the side it opens to, else "P" (pravé); none for
/// anything but a door with a leaf.
pub fn door_hand(model: &Model, id: ElementId) -> Option<&'static str> {
    let ElementKind::Opening(o) = &model.get(id)?.kind else {
        return None;
    };
    if o.kind != OpeningKind::Door || o.is_garage() {
        return None;
    }
    let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
        return None;
    };
    let u = w.opening_mid(o).1;
    // the side it swings to, and the jamb its hinges are on
    let swing = if o.faces_left(w) { u.perp() } else { -u.perp() };
    let hinge = if o.flip_hand { u } else { -u };
    // seen from the swing side, looking at the wall, right is swing.perp()
    Some(if hinge.dot(swing.perp()) < 0.0 {
        "L"
    } else {
        "P"
    })
}

/// The way a door's or window's tag may stand off its wall in a plan (a
/// unit vector square to the wall, in the view); none for other tags.
pub fn tag_normal(model: &Model, view: &View, tag: &creabim_core::Tag) -> Option<DVec2> {
    // (one showing parameters picked for it is a block of lines, placed
    // freely)
    if !matches!(view.kind, ViewKind::Plan { .. }) || tag.is_custom() {
        return None;
    }
    let ElementKind::Opening(o) = &model.get(tag.host)?.kind else {
        return None;
    };
    if !matches!(o.kind, OpeningKind::Door | OpeningKind::Window) {
        return None;
    }
    let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
        return None;
    };
    let project = Projector::of(model, view)?;
    let n = w.opening_mid(o).1.perp().extend(0.0);
    let d = project.project(n) - project.project(DVec3::ZERO);
    (d.length() > 0.5).then(|| d.normalize())
}

/// A door's widest leaf, and how far from its wall's middle the arcs its
/// leaves sweep reach, as the plan draws them; none without a leaf.
fn leaf_reach(
    model: &Model,
    o: &creabim_core::Opening,
    w: &creabim_core::Wall,
) -> Option<(f64, f64)> {
    let asm = model
        .get(o.host)
        .and_then(|h| creabim_core::assembly_of(model, h))
        .map(|x| x.1);
    let left = o.faces_left(w);
    crate::opening::leaf_boxes(o, w, asm)
        .iter()
        .map(|b| {
            let r = b.hi.x - b.lo.x;
            let s = if left { b.hi.y } else { -b.lo.y };
            (r, s + r)
        })
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
}

/// A length in decimetres as the office writes it: 600 mm "6", 450 mm
/// "4,5".
/// The mark a radiator's valve of `kind` has in its label and the
/// legend: TRV the thermostatic valve, RV the return valve.
pub fn radiator_valve_mark(kind: &str) -> Option<&'static str> {
    match kind {
        "termostaticky" => Some("TRV"),
        "spiatocka" => Some("RV"),
        _ => None,
    }
}

/// The valves at a radiator: on the heating pipes of its storey within
/// its half length and 0,5 m of its middle; each with its mark, DN,
/// product and presetting.
pub fn radiator_valves(
    model: &Model,
    e: &creabim_core::Element,
) -> Vec<(
    &'static str,
    u32,
    Option<&'static creabim_services::herzvalves::HerzValve>,
    Option<String>,
)> {
    use creabim_services::herzvalves;
    let ElementKind::Object(ob) = &e.kind else {
        return vec![];
    };
    let Some(h) = creabim_core::objects::type_of(model, e)
        .and_then(|t| t.catalogue.as_deref())
        .and_then(creabim_core::catalogue::radiators::Heater::of_key)
    else {
        return vec![];
    };
    let len = match h {
        creabim_core::catalogue::radiators::Heater::Panel(p) => p.length,
        creabim_core::catalogue::radiators::Heater::Towel(t) => t.length,
    } as f64
        / 1000.0;
    let at = ob.to_plan(glam::DVec2::ZERO);
    let mut out: Vec<_> = model
        .iter()
        .filter_map(|v| {
            let ElementKind::Valve(x) = &v.kind else {
                return None;
            };
            let mark = radiator_valve_mark(&x.kind)?;
            let ElementKind::Pipe(p) = &model.get(x.pipe)?.kind else {
                return None;
            };
            if p.level != ob.level {
                return None;
            }
            let q = p.start.lerp(p.end, x.t);
            if glam::DVec2::new(q.x, q.y).distance(at) > len / 2.0 + 0.5 {
                return None;
            }
            let dn = herzvalves::dn_for(p.outer_mm, p.inner_mm);
            let product = match x.product.as_deref() {
                Some("") => None,
                Some(id) => herzvalves::by_id(id),
                None => herzvalves::default_for(&x.kind, "ukur", dn),
            };
            Some((mark, dn, product, x.preset.clone()))
        })
        .collect();
    // the return valve first, as the office writes it
    out.sort_by_key(|v| v.0 != "RV");
    out
}

/// A radiator valve's short name in a label: "TS-90-V", "RL-5".
pub fn valve_short(h: &creabim_services::herzvalves::HerzValve) -> &'static str {
    match h.id {
        "HZ-TS90V" => "TS-90-V",
        "HZ-TS98V" => "TS-98-V",
        "HZ-RL5" => "RL-5",
        "HM-VEXACT2" => "V-exact II",
        "HM-REGULUX" => "Regulux",
        _ => h.id,
    }
}

/// A presetting as the sample writes it: "2,0", "0,25".
fn preset_text(p: &str) -> String {
    match p.replace(',', ".").parse::<f64>() {
        Ok(v) if (v - v.round()).abs() < 1e-9 => format!("{v:.1}").replace('.', ","),
        _ => p.replace('.', ","),
    }
}

/// A radiator's type code: "21VK/50 100" (KORADO RADIK VK: panels and
/// convector sheets, VK, height and length) or "KLCM/122/50" (KORADO
/// KORALUX LINEAR CLASSIC-M: height and width), every size in cm, after
/// the office's sample (George 2026-11-29).
pub fn radiator_code(h: &creabim_core::catalogue::radiators::Heater) -> String {
    use creabim_core::catalogue::radiators::cm;
    use creabim_core::catalogue::radiators::Heater;
    match h {
        Heater::Panel(p) => format!(
            "{}{}/{} {}",
            p.kind.number(),
            p.range().mark,
            cm(p.height),
            cm(p.length)
        ),
        Heater::Towel(t) => format!("{}/{}/{}", t.range().mark, cm(t.height), cm(t.length)),
    }
}

/// A radiator's design output, W: as the heating calculation wrote it,
/// else the maker's output (KORADO's tables by its size) at the heating
/// calculation's saved temperatures.
pub fn radiator_output_w(model: &Model, id: ElementId) -> Option<f64> {
    use creabim_services::heating;
    creabim_core::results::of(model, id)
        .into_iter()
        .filter(|(s, _)| s.calc == "heating")
        .flat_map(|(_, v)| v)
        .find(|v| v.key == "power")
        .and_then(|v| v.number())
        .or_else(|| {
            let s: heating::HeatSettings = creabim_core::results::settings_of(model, "heating")?;
            heating::radiator_w(model, id, &s)
        })
        .or_else(|| at_saved_temperatures(model, id))
        .filter(|w| *w > 0.0)
}

/// A radiator's output, W, by the maker's table at the temperatures the
/// underfloor heating window gives the radiators on its manifold, else
/// those of the radiators window, as written with their results, in its
/// room at the room's θint from the heat loss calculation (20 °C while
/// that is not written).
fn at_saved_temperatures(model: &Model, id: ElementId) -> Option<f64> {
    use creabim_core::catalogue::radiators::Heater;
    use creabim_services::{floorheat, radiators};
    let e = model.get(id)?;
    let h = creabim_core::objects::type_of(model, e)
        .and_then(|t| t.catalogue.as_deref())
        .and_then(Heater::of_key)?;
    let (supply, ret) =
        creabim_core::results::settings_of::<floorheat::Settings>(model, "floorheat")
            .filter(|f| f.radiators.contains(&id))
            .map(|f| (f.radiator_supply_c, f.radiator_return_c))
            .or_else(|| {
                creabim_core::results::settings_of::<radiators::Settings>(model, "radiators")
                    .map(|r| (r.supply_c, r.return_c))
            })?;
    let ElementKind::Object(ob) = &e.kind else {
        return None;
    };
    let at = ob.to_plan(glam::DVec2::ZERO);
    let ti = model
        .iter()
        .find(|r| match &r.kind {
            ElementKind::Room(room) => {
                room.level == ob.level
                    && creabim_core::room::shape_of(model, room)
                        .is_some_and(|s| creabim_core::polygon::contains(&s.outline, at))
            }
            _ => false,
        })
        .and_then(|r| {
            creabim_core::results::of(model, r.id)
                .into_iter()
                .flat_map(|(_, v)| v)
                .find(|v| v.key == "ti")
                .and_then(|v| v.number())
        })
        .unwrap_or(20.0);
    Some(h.output_w(radiators::delta_t(supply, ret, ti)))
}

/// Is the radiator fed from the underfloor heating's manifold?
fn on_ufh_manifold(model: &Model, id: ElementId) -> bool {
    creabim_core::results::settings_of::<creabim_services::floorheat::Settings>(model, "floorheat")
        .is_some_and(|f| f.radiators.contains(&id))
}

/// A radiator's label: its type code ("21VK/50 100") and under it each of
/// its valves, its type, DN and presetting ("TS-98-V/10/3,0", "RL-5/10";
/// a valve wide open has no presetting written), after the office's
/// sample (George 2026-11-29).
fn radiator_text(model: &Model, e: &creabim_core::Element) -> Option<String> {
    use creabim_core::catalogue::radiators::Heater;
    if !matches!(e.kind, ElementKind::Object(_)) {
        return None;
    }
    let h = creabim_core::objects::type_of(model, e)
        .and_then(|t| t.catalogue.as_deref())
        .and_then(Heater::of_key)?;
    let mut rows = vec![];
    if let Some(w) = radiator_output_w(model, e.id) {
        rows.push(format!("{w:.0} W"));
    }
    rows.push(radiator_code(&h));
    let mut valves = radiator_valves(model, e);
    // the thermostatic valve first, then the return
    valves.sort_by_key(|v| v.0 != "TRV");
    // the valves side by side on one line (George 2026-11-30)
    let mut line = vec![];
    for (mark, dn, product, preset) in valves {
        let dn = product.map_or(dn, |h| h.size_for(dn).dn);
        let name = product.map_or(mark, valve_short);
        let open = |p: &str| {
            product.is_some_and(|h| {
                h.presets_of(h.size_for(dn))
                    .iter()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .is_some_and(|m| m.0 == p)
            })
        };
        line.push(match preset {
            Some(p) if !open(&p) => format!("{name}/{dn}/{}", preset_text(&p)),
            _ => format!("{name}/{dn}"),
        });
    }
    if !line.is_empty() {
        rows.push(line.join("  "));
    }
    Some(rows.join("\n"))
}

/// A circulation pump's label: "OČ – Grundfos COMFORT 15-14 BX PM" over
/// "Q = 30 l/h, H = 1,07 m"; the letters are those of the office's sheet
/// of valve symbols (znaceni_armatur.pdf: Oběhové čerpadlo OČ).
pub fn pump_text(v: &creabim_core::mep::Valve) -> String {
    let name = v
        .product
        .as_deref()
        .and_then(creabim_services::circpump::by_id)
        .map_or_else(|| "Cirkulačné čerpadlo".to_string(), |p| p.full_name());
    let mut s = format!("OČ – {name}");
    if let (Some(q), Some(h)) = (v.flow_m3h, v.head_m) {
        s.push_str(&format!(
            "\nQ = {:.0} l/h, H = {} m",
            q * 1000.0,
            format!("{h:.2}").replace('.', ",")
        ));
    }
    s
}

/// The look tag `t` is drawn with, and what of its host sets it.
pub(crate) struct TagLook {
    pub look: TextLook,
    /// A site object's abbreviation: its letters alone.
    pub abbreviation: bool,
    /// A radiator's label: its text alone.
    pub radiator: bool,
}

/// The look of tag `t` in its drawing: its style's with its own settings
/// over it, and what its kind of host changes.
pub(crate) fn tag_look(model: &Model, t: &creabim_core::Tag) -> TagLook {
    let own = t.is_custom();
    let mut look = look_of(model, t.style, t.color);
    look.leader_end = t.leader_end.or(look.leader_end);
    look.back |= t.back;
    if let Some(size) = t.size {
        look.size = size;
    }
    // a site object's abbreviation (VŠ, RŠ): its letters alone, moved
    // freely (George 2026-12-03), in its network's colour, as the samples
    // write them
    let abbreviation = model
        .get(t.host)
        .filter(|h| !t.material && !own && crate::siteobjects::abbreviation(model, h).is_some());
    if let Some(h) = abbreviation {
        look.shape = TagShape::TextOnly;
        if t.color.is_none() {
            if let Some(k) = crate::siteobjects::network(model, h) {
                look.rgb = Some(k.rgb());
            }
        }
    }
    // a radiator's label is its text alone on an opaque background, moved
    // freely with no line back to the radiator (George 2026-11-28)
    let radiator = !t.material
        && !own
        && model
            .get(t.host)
            .is_some_and(|h| radiator_text(model, h).is_some());
    if radiator {
        look.shape = TagShape::TextOnly;
        look.back = true;
        // a radiator on the underfloor heating's manifold in its pipes'
        // green (George 2026-11-30); one on radiator heating drawn by
        // hand in the ink
        if on_ufh_manifold(model, t.host) {
            look.rgb = Some(crate::heatplan::RADIATOR);
        }
    }
    TagLook {
        look,
        abbreviation: abbreviation.is_some(),
        radiator,
    }
}

/// What tag `t` reads: the parameters picked for it, its host's material,
/// or its usual text; and whether it sits in a circle.
pub fn tag_reads(model: &Model, t: &creabim_core::Tag) -> (String, bool) {
    if t.is_custom() {
        if let Some(text) = crate::tagfields::text(model, t.host, &t.shows) {
            return (text, false);
        }
    }
    if t.material {
        return (material_text(model, t.host), false);
    }
    tag_text(model, t.host)
}

pub fn tag_text(model: &Model, id: ElementId) -> (String, bool) {
    let Some(e) = model.get(id) else {
        return (String::new(), false);
    };
    let material = creabim_core::material_of(model, e).map(|(m, _)| m.name.clone());
    let units = creabim_core::units::number_format(model, creabim_core::NumberKind::Tags, None)
        .units(&model.units());
    let tag = |m: f64| creabim_core::write_number(model, creabim_core::NumberKind::Tags, None, m);
    let with_material = |t: f64| match &material {
        Some(m) => format!("{m} {}", tag(t)),
        None => tag(t),
    };
    // a roof's timber or a steel member: its position, D-01, in a circle
    // (George's sample krov 2026-11-26)
    if creabim_core::framing::of(e).is_some() {
        if let Some((m, _)) = creabim_core::framing::mark_of(model, id) {
            return (m, true);
        }
    }
    // a lintel or ring beam: its position, P1 or V1, in a circle, as the
    // office's výkres tvaru marks them (George 2026-11-24)
    if matches!(e.kind, ElementKind::Beam(_)) {
        if let Some(m) = crate::structural::beam_mark(model, id) {
            return (m, true);
        }
    }
    // a circulation pump: its letters, its make and its duty point
    // (George 2026-12-04)
    if let ElementKind::Valve(v) = &e.kind {
        if v.kind == "cerpadlo" {
            return (pump_text(v), false);
        }
    }
    // a mark, typed or numbered by the project's rules, is what it reads
    if !matches!(e.kind, ElementKind::Object(_)) {
        if let Some(m) = creabim_core::marks::mark_of(model, id) {
            // doors and windows in a circle, as the office marks them
            let round = matches!(&e.kind, ElementKind::Opening(o)
                if matches!(o.kind, OpeningKind::Door | OpeningKind::Window));
            // a door's mark (STN 01 3420): left or right over its number
            if let Some(hand) = door_hand(model, id) {
                return (format!("{hand}\n{m}"), true);
            }
            return (m, round);
        }
    }
    if let Some(hand) = door_hand(model, id) {
        return (format!("{hand}\n{}", e.name), true);
    }
    // a device on the ducts: its position in a circle (George 2026-11-25)
    if matches!(e.kind, ElementKind::Valve(_)) {
        if let Some(p) = crate::mep::air_positions(model)
            .iter()
            .find(|p| p.valves.contains(&id))
        {
            return (p.label(), true);
        }
    }
    // a radiator: its kind and size, its valves under it (George
    // 2026-11-28, the rule for every radiator)
    if let Some(t) = radiator_text(model, e) {
        return (t, false);
    }
    match &e.kind {
        ElementKind::Opening(o) => (e.name.clone(), o.kind == OpeningKind::Door),
        ElementKind::Wall(w) => (with_material(w.thickness), false),
        ElementKind::Slab(s) => (with_material(s.thickness), false),
        ElementKind::Column(c) => (c.profile.label_in(&units), false),
        ElementKind::Beam(b) => (format!("{} × {}", tag(b.width), tag(b.depth)), false),
        ElementKind::Roof(r) => (
            format!("{} {:.0}°", with_material(r.thickness), r.pitch),
            false,
        ),
        // a site object: its abbreviation (George 2026-12-03)
        ElementKind::Object(_) if crate::siteobjects::abbreviation(model, e).is_some() => (
            crate::siteobjects::abbreviation_text(model, e).unwrap_or_default(),
            false,
        ),
        // furniture and fixtures: their type's mark, in a circle like doors
        ElementKind::Object(_) => match creabim_core::marks::object_mark(model, e) {
            Some(m) => (m, true),
            None => (e.name.clone(), false),
        },
        ElementKind::Footing(f) => (crate::tagfields::footing_size(model, f), false),
        ElementKind::Room(_) => (room_tag_text(model, id, &[]), false),
        // a building pit: its name and the slope of its sides
        ElementKind::Site(s) => (
            crate::excavplan::pit_text(model, e, s)
                .unwrap_or_else(|| crate::tagfields::usual(model, e)),
            false,
        ),
        // a ceiling: its height above the floor, as reflected ceiling plans write it
        ElementKind::Ceiling(c) => (format!("CLG +{}", tag(c.height)), false),
        ElementKind::Pipe(p) => (crate::mep::pipe_text(p), false),
        // what else there is: a chimney with its flues and size, a valve
        // by its kind, the rest by its name (George 2026-12-25)
        _ => (crate::tagfields::usual(model, e), false),
    }
}

/// What a room's tag reads: each of `fields` on its own line (the room's
/// name, number and area when there are none), its name in capitals and
/// its number and area side by side; fields the room has no value for are
/// left out.
pub fn room_tag_text(model: &Model, id: ElementId, fields: &[RoomField]) -> String {
    let Some(e) = model.get(id) else {
        return String::new();
    };
    if !matches!(e.kind, ElementKind::Room(_)) {
        return e.name.clone();
    }
    let fields = if fields.is_empty() {
        &RoomField::DEFAULT[..]
    } else {
        fields
    };
    let mut lines: Vec<String> = Vec::new();
    let mut joined = false;
    for (i, f) in fields.iter().enumerate() {
        let value = f.value(model, id);
        if value.is_empty() {
            continue;
        }
        let value = if *f == RoomField::Name {
            value.to_uppercase()
        } else {
            value
        };
        // the area goes beside the number written just before it
        if *f == RoomField::Area && joined && i > 0 && fields[i - 1] == RoomField::Number {
            if let Some(last) = lines.last_mut() {
                last.push_str("  ");
                last.push_str(&value);
                continue;
            }
        }
        joined = *f == RoomField::Number;
        lines.push(value);
    }
    lines.join("\n")
}

/// A room's tag as drawing text: its lines stacked and centred on `at`.
pub fn room_tag_item(id: ElementId, text: String, at: DVec2, look: TextLook, mm: f64) -> PlanItem {
    // its lines centred by their real widths (MU29)
    let mut look = look;
    if look.align == creabim_core::TextAlign::Usual {
        look.align = creabim_core::TextAlign::Centre;
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let width = lines.iter().map(|l| look.width(l)).fold(0.0, f64::max) * mm;
    let step = look.size * 1.5 * mm;
    let start = at + DVec2::new(-width / 2.0, step * (lines.len() - 1) as f64 / 2.0);
    PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Note {
                at: start,
                leader: None,
                elbow: None,
                angle: 0.0,
            },
            text,
            look,
            mm,
        }),
    }
}

/// A room's tag laid out as `style` says, centred on `at`: each line its
/// own drawing text. Stacked writes the name in capitals and semibold, the
/// area below it and the number small and last; Inline is
/// [`room_tag_text`] in one block. A tag moved out of its room (`room` is
/// its outline in the drawing) gets a leader back to `centre`.
#[allow(clippy::too_many_arguments)]
pub fn room_tag_items(
    model: &Model,
    id: ElementId,
    room: ElementId,
    fields: &[RoomField],
    at: DVec2,
    centre: DVec2,
    outline: Option<&[DVec2]>,
    look: TextLook,
    mm: f64,
    style: creabim_core::styles::RoomTagStyle,
) -> Vec<PlanItem> {
    use creabim_core::styles::RoomTagStyle;
    let outside = outline.is_some_and(|o| o.len() > 2 && !creabim_core::polygon::contains(o, at));
    let mut out = match style {
        RoomTagStyle::Inline => {
            vec![room_tag_item(
                id,
                room_tag_text(model, room, fields),
                at,
                look,
                mm,
            )]
        }
        RoomTagStyle::Stacked => {
            let order: &[RoomField] = if fields.is_empty() {
                &[RoomField::Name, RoomField::Area, RoomField::Number]
            } else {
                fields
            };
            let lines: Vec<(String, TextLook)> = order
                .iter()
                .filter_map(|f| {
                    let v = f.value(model, room);
                    if v.is_empty() {
                        return None;
                    }
                    let mut l = look;
                    Some(match f {
                        RoomField::Name => {
                            l.bold = true;
                            (v.to_uppercase(), l)
                        }
                        RoomField::Number => {
                            l.size *= 0.72;
                            (v, l)
                        }
                        _ => {
                            l.size *= 0.9;
                            (v, l)
                        }
                    })
                })
                .collect();
            let steps: Vec<f64> = lines.iter().map(|(_, l)| l.size * 1.45 * mm).collect();
            let total: f64 = steps.iter().sum::<f64>() - steps.last().copied().unwrap_or(0.0);
            let mut y = at.y + total / 2.0;
            let mut items = vec![];
            // left or right aligned: every line against the block's edge
            let block = lines
                .iter()
                .map(|(t, l)| l.width(t) * mm)
                .fold(0.0, f64::max);
            for ((text, l), step) in lines.into_iter().zip(steps) {
                let w = l.width(&text) * mm;
                let x = match look.align {
                    creabim_core::TextAlign::Left => at.x - block / 2.0 + w / 2.0,
                    creabim_core::TextAlign::Right => at.x + block / 2.0 - w / 2.0,
                    _ => at.x,
                };
                items.push(room_tag_item(id, text, DVec2::new(x, y), l, mm));
                y -= step;
            }
            items
        }
        RoomTagStyle::NumberBadge | RoomTagStyle::Boxed => {
            let value = |f: RoomField| {
                let shown = fields.is_empty() || fields.contains(&f);
                Some(f.value(model, room)).filter(|v| shown && !v.is_empty())
            };
            let (name, number, area) = (
                value(RoomField::Name),
                value(RoomField::Number),
                value(RoomField::Area),
            );
            let mut bold = look;
            bold.bold = true;
            let mut small = look;
            small.size *= 0.72;
            let mut mid = look;
            mid.size *= 0.9;
            let pen = crate::plan::Pen::Symbol;
            let rect = |lo: DVec2, hi: DVec2| PlanItem::Polygon {
                id,
                pen,
                points: vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)],
            };
            let mut items = vec![];
            if style == RoomTagStyle::NumberBadge {
                // the number in a small outline on top, the name, the area
                let step = look.size * 1.45 * mm;
                let rows = [number.is_some(), name.is_some(), area.is_some()]
                    .iter()
                    .filter(|r| **r)
                    .count();
                let mut y = at.y + step * (rows.saturating_sub(1)) as f64 / 2.0;
                if let Some(n) = number {
                    let w = small.width(&n) * mm + 1.6 * mm;
                    let h = small.size * 1.5 * mm;
                    let c = DVec2::new(at.x, y);
                    items.push(PlanItem::Polygon {
                        id,
                        pen,
                        points: (0..20)
                            .map(|i| {
                                // a stadium round the number
                                let t = i as f64 / 20.0 * std::f64::consts::TAU;
                                let (cx, cy) = (t.cos(), t.sin());
                                let half = (w - h).max(0.0) / 2.0;
                                c + DVec2::new(cx * h / 2.0 + half * cx.signum(), cy * h / 2.0)
                            })
                            .collect(),
                    });
                    items.push(room_tag_item(id, n, c, small, mm));
                    y -= step;
                }
                if let Some(n) = name {
                    items.push(room_tag_item(
                        id,
                        n.to_uppercase(),
                        DVec2::new(at.x, y),
                        bold,
                        mm,
                    ));
                    y -= step;
                }
                if let Some(a) = area {
                    items.push(room_tag_item(id, a, DVec2::new(at.x, y), mid, mm));
                }
            } else {
                // a box: the name, and a footer with the number and area
                let pad = 1.2 * mm;
                let top = name
                    .as_ref()
                    .map_or(0.0, |n| bold.width(&n.to_uppercase()) * mm);
                // text drawn on screen runs a little wider than the
                // estimate, so the footer leaves room and a divider
                let foot_gap = 2.0 * pad;
                let nw = number.as_ref().map_or(0.0, |n| small.width(n) * mm * 1.15);
                let aw = area.as_ref().map_or(0.0, |a| mid.width(a) * mm * 1.15);
                let foot = nw + aw + foot_gap;
                let w = top.max(foot) + 2.0 * pad;
                let h_top = look.size * 1.6 * mm;
                let h_foot = look.size * 1.4 * mm;
                let lo = DVec2::new(at.x - w / 2.0, at.y - (h_top + h_foot) / 2.0);
                let hi = DVec2::new(at.x + w / 2.0, at.y + (h_top + h_foot) / 2.0);
                let split = hi.y - h_top;
                items.push(rect(lo, hi));
                items.push(PlanItem::Line {
                    id,
                    pen,
                    a: DVec2::new(lo.x, split),
                    b: DVec2::new(hi.x, split),
                });
                if let Some(n) = name {
                    items.push(room_tag_item(
                        id,
                        n.to_uppercase(),
                        DVec2::new(at.x, split + h_top / 2.0),
                        bold,
                        mm,
                    ));
                }
                let fy = lo.y + h_foot / 2.0;
                if number.is_some() && area.is_some() {
                    let x = lo.x + 2.0 * pad + nw;
                    items.push(PlanItem::Line {
                        id,
                        pen,
                        a: DVec2::new(x, lo.y),
                        b: DVec2::new(x, split),
                    });
                }
                if let Some(n) = number {
                    items.push(room_tag_item(
                        id,
                        n,
                        DVec2::new(lo.x + pad + nw / 2.0, fy),
                        small,
                        mm,
                    ));
                }
                if let Some(a) = area {
                    items.push(room_tag_item(
                        id,
                        a,
                        DVec2::new(hi.x - pad - aw / 2.0, fy),
                        mid,
                        mm,
                    ));
                }
            }
            items
        }
    };
    if outside {
        // a leader from the tag back to its room
        let gap = look.size * mm;
        let d = centre - at;
        if d.length() > gap * 2.0 {
            let from = at + d.normalize() * gap * 1.5;
            out.push(PlanItem::Line {
                id,
                pen: crate::plan::Pen::Symbol,
                a: from,
                b: centre,
            });
            out.push(PlanItem::Polygon {
                id,
                pen: crate::plan::Pen::Symbol,
                points: (0..12)
                    .map(|i| {
                        let t = i as f64 / 12.0 * std::f64::consts::TAU;
                        centre + DVec2::new(t.cos(), t.sin()) * 0.6 * mm
                    })
                    .collect(),
            });
        }
    }
    out
}

/// A linear dimension's items, one per stretch: a chain (PilonDesigner's
/// reťazová kóta) is one dimension line through all its points, each
/// stretch between neighbours along it measured. A stretch across a whole
/// door or window reads its width over the line and its height (and a
/// window's sill) under it, STN 01 3420.
/// One witness line of a linear dimension (see [`witness_ends`]).
#[derive(Clone, Copy, Debug)]
pub struct WitnessEnd {
    /// The point's place in [`creabim_core::Dimension::points`].
    pub index: usize,
    /// The point measured, in the view's drawing.
    pub point: DVec2,
    /// Where its witness line meets the dimension line.
    pub foot: DVec2,
    /// Where its witness line starts: dragged, or at the point.
    pub start: DVec2,
}

impl WitnessEnd {
    /// The way from the dimension line out to the point (along the
    /// witness line); square to the line when the point is on it.
    pub fn out(&self, normal: DVec2) -> DVec2 {
        let d = self.point - self.foot;
        if d.length() > 1e-9 {
            d.normalize()
        } else {
            normal
        }
    }

    /// How far it starts from the dimension line.
    pub fn reach(&self) -> f64 {
        self.start.distance(self.foot)
    }
}

/// The witness lines of a linear dimension, each with where it starts:
/// its own reach where it was dragged, else the measured point. With the
/// dimension line's normal (to the left of its run).
pub fn witness_ends(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
) -> Option<(Vec<WitnessEnd>, DVec2)> {
    let a = resolve(model, view, &d.a)?;
    let b = resolve(model, view, &d.b)?;
    let (b2, _) = squared(d.axis, a, b)?;
    let u = (b2 - a).normalize_or_zero();
    let n = u.perp();
    let ends = d
        .points()
        .enumerate()
        .filter_map(|(index, p)| {
            let point = resolve(model, view, p)?;
            let foot = a + u * (point - a).dot(u) + n * d.offset;
            let mut w = WitnessEnd {
                index,
                point,
                foot,
                start: point,
            };
            if let Some(r) = d.reach.get(index).copied().flatten() {
                w.start = foot + w.out(-n * d.offset.signum()) * r.max(0.0);
            }
            Some(w)
        })
        .collect();
    Some((ends, n))
}

pub fn linear_items(
    model: &Model,
    view: &View,
    id: ElementId,
    d: &creabim_core::Dimension,
) -> Vec<PlanItem> {
    let (Some(a), Some(b)) = (resolve(model, view, &d.a), resolve(model, view, &d.b)) else {
        return vec![];
    };
    let Some((b2, witness)) = squared(d.axis, a, b) else {
        return vec![];
    };
    let num = |v: f64| {
        spaced(&creabim_core::write_number(
            model,
            creabim_core::NumberKind::Dimensions,
            d.format,
            v,
        ))
    };
    let below_text = |h: f64, sill: Option<f64>| match sill {
        Some(s) => format!("{} ({})", num(h), num(s)),
        None => num(h),
    };
    let look = look_of(model, d.style, d.color);
    // where each witness line starts, by the point's place
    let ends = if d.reach.iter().any(|r| r.is_some()) {
        witness_ends(model, view, d)
            .map(|e| e.0)
            .unwrap_or_default()
    } else {
        vec![]
    };
    let start = |i: usize, q: DVec2| ends.iter().find(|e| e.index == i).map_or(q, |e| e.start);
    let place = |i: usize| {
        let shift = d.texts.get(i).copied().flatten();
        crate::plan::DimPlace {
            shift: shift.unwrap_or_default(),
            manual: shift.is_some(),
            leader: shift.is_some(),
            short: d.short,
            back: d.back || look.back,
        }
    };
    if !d.is_chain() {
        let len = a.distance(b2);
        let below = opening_below(model, d, len)
            .or_else(|| opening_of_span(model, view, a, b))
            .map(|(h, s)| below_text(h, s));
        let witness = if ends.is_empty() {
            witness
        } else {
            Some([start(0, a), start(1, b)])
        };
        return vec![PlanItem::Dimension {
            id,
            a,
            b: b2,
            offset: d.offset,
            text: num(len),
            look,
            witness,
            breaks: vec![],
            below,
            place: place(0),
        }];
    }
    let u = (b2 - a).normalize_or_zero();
    let mut marks: Vec<(f64, DVec2, &HostPoint, usize)> = d
        .points()
        .enumerate()
        .filter_map(|(k, p)| {
            let q = resolve(model, view, p)?;
            Some(((q - a).dot(u), q, p, k))
        })
        .collect();
    marks.sort_by(|x, y| x.0.total_cmp(&y.0));
    marks.dedup_by(|y, x| (y.0 - x.0).abs() < 1e-4);
    marks
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let ((sa, pa, ha, ka), (sb, pb, hb, kb)) = (w[0], w[1]);
            let len = sb - sa;
            let below = opening_between(model, ha, hb, len)
                .or_else(|| opening_of_span(model, view, pa, pb))
                .map(|(h, s)| below_text(h, s));
            PlanItem::Dimension {
                id,
                a: a + u * sa,
                b: a + u * sb,
                offset: d.offset,
                text: if d.eq { "EQ".to_string() } else { num(len) },
                look,
                witness: Some([start(ka, pa), start(kb, pb)]),
                breaks: vec![],
                below,
                place: place(i),
            }
        })
        .collect()
}

/// A number with its thousands apart, as the drawings write millimetres:
/// `1 970`. Text that is not a whole number stays as it is.
pub fn spaced(text: &str) -> String {
    if text.len() < 4 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + text.len() / 3);
    for (i, c) in text.chars().enumerate() {
        if i > 0 && (text.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    out
}

/// Put the text of each stretch too short for it beside the stretch, as
/// PilonDesigner does: a chain's first stretch before its start, its last
/// past its end, one inside past the mark towards the neighbour with room
/// beside its own text, and where neither has room a row higher with a
/// leader. Texts moved by hand stay. `mm` is drawing units per paper mm.
pub fn place_dimension_texts(items: &mut [PlanItem], mm: f64) {
    // what each dimension item needs along its line, and its length
    struct Run {
        k: usize,
        a: DVec2,
        b: DVec2,
        w: f64,
        up: DVec2,
        lm: f64,
        manual: bool,
        below: bool,
    }
    let runs: Vec<Run> = items
        .iter()
        .enumerate()
        .filter_map(|(k, it)| {
            let PlanItem::Dimension {
                a,
                b,
                offset,
                text,
                look,
                witness,
                below,
                place,
                ..
            } = it
            else {
                return None;
            };
            let g = dimension_geometry(*a, *b, *offset, *witness, look, mm);
            let (pa, pb) = g.ends_at;
            let w = below
                .iter()
                .map(|t| look.width(t))
                .fold(look.width(text), f64::max)
                * mm;
            Some(Run {
                k,
                a: pa,
                b: pb,
                w,
                up: (g.text_at - (pa + pb) / 2.0).normalize_or_zero(),
                lm: look.size * mm,
                manual: place.manual,
                below: below.is_some(),
            })
        })
        .collect();
    for (i, r) in runs.iter().enumerate() {
        let len = r.a.distance(r.b);
        if r.manual || len < 1e-9 || len >= r.w + 0.4 * r.lm {
            continue;
        }
        let u = (r.b - r.a) / len;
        // the stretch that carries on along the line from `p`, be it of
        // this dimension or of another: how much room it has beside its
        // own text
        let room = |p: DVec2| {
            runs.iter()
                .enumerate()
                .filter(|(j, o)| {
                    *j != i
                        && (o.a.distance(p) < 1e-6 || o.b.distance(p) < 1e-6)
                        && (o.b - o.a).perp_dot(u).abs() < 1e-6 * o.a.distance(o.b).max(1.0)
                })
                .map(|(_, o)| o.a.distance(o.b) / 2.0 - o.w / 2.0)
                .reduce(f64::min)
        };
        let gap = 0.5 * r.lm;
        // from the middle of the stretch to beside it
        let before = -u * (len / 2.0 + r.w / 2.0 + gap);
        let after = u * (len / 2.0 + r.w / 2.0 + gap);
        let need = r.w + 2.0 * gap;
        let (shift, leader) = match (room(r.a), room(r.b)) {
            // the line ends here: past its end
            (_, None) => (after, false),
            (None, _) => (before, false),
            (Some(left), Some(right)) if left.max(right) >= need => {
                (if left >= right { before } else { after }, false)
            }
            // nowhere beside: a row higher, every other one higher still
            _ => {
                let rows = if r.below { 2.6 } else { 1.5 } + if i % 2 == 1 { 0.0 } else { 1.4 };
                (r.up * r.lm * rows, true)
            }
        };
        if let PlanItem::Dimension { place, .. } = &mut items[r.k] {
            place.shift = shift;
            place.leader = leader;
        }
    }
}

/// A chain without its point `i` (0 is `a`, then the further points, then
/// `b`), keeping its line where it is: an end taken out is replaced by the
/// next point in along the line. None when only two points are left.
pub fn without_point(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
    i: usize,
) -> Option<creabim_core::Dimension> {
    if !d.is_chain() || i > d.mids.len() + 1 {
        return None;
    }
    let (a, b) = (resolve(model, view, &d.a)?, resolve(model, view, &d.b)?);
    let (b2, _) = squared(d.axis, a, b)?;
    let u = (b2 - a).normalize_or_zero();
    let mut out = d.clone();
    let along = |p: &HostPoint| resolve(model, view, p).map_or(0.0, |q| (q - a).dot(u));
    // what is left, in order along the line: its ends are the outermost,
    // so the line keeps its direction and its side
    let mut left: Vec<HostPoint> = d
        .points()
        .enumerate()
        .filter(|(k, _)| *k != i)
        .map(|(_, p)| *p)
        .collect();
    left.sort_by(|x, y| along(x).total_cmp(&along(y)));
    out.b = left.pop()?;
    out.a = left.remove(0);
    out.mids = left;
    // the line keeps its place: offset is measured from `a`
    let q = resolve(model, view, &out.a)?;
    out.offset += (a - q).dot(u.perp());
    // the numbers dragged aside belonged to the old stretches
    out.texts.clear();
    Some(out)
}

/// The dimension `d` with its points kept on the walls they stand on, so
/// that it follows them when they move (PilonDesigner's kóty zviazané s
/// prvkami): a point clicked where lines cross, on a layer's face or on a
/// corner belongs to no element by itself. Of the walls a point is on, it
/// goes to the one whose face the dimension measures to, else to one
/// whose end it is at, else to any. Points on doors and windows stay.
pub fn rehosted(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
) -> creabim_core::Dimension {
    let mut out = d.clone();
    let ViewKind::Plan { level, .. } = view.kind else {
        return out;
    };
    let (Some(a), Some(b)) = (resolve(model, view, &d.a), resolve(model, view, &d.b)) else {
        return out;
    };
    let Some((b2, _)) = squared(d.axis, a, b) else {
        return out;
    };
    let u = (b2 - a).normalize_or_zero();
    const NEAR: f64 = 2e-3;
    for p in out.points_mut() {
        let on_opening = p.host.is_some_and(|h| {
            matches!(
                model.get(h).map(|e| &e.kind),
                Some(ElementKind::Opening(_) | ElementKind::Pipe(_))
            )
        });
        if on_opening {
            continue;
        }
        let Some(q) = resolve(model, view, p) else {
            continue;
        };
        // a point at a door's or window's jamb is the opening's, as
        // PilonDesigner binds it: the dimension goes with the opening
        if let Some(o) = jamb_at(model, level, q, NEAR) {
            *p = attach(model, view, Some(o), q);
            continue;
        }
        // a point on a pipe (its axis or its outline) is the pipe's: the
        // dimension then goes with the pipe and moves it when typed
        let on_pipe = model.iter().find_map(|e| {
            let ElementKind::Pipe(pp) = &e.kind else {
                return None;
            };
            if pp.level != level {
                return None;
            }
            let (a, b) = (pp.start.truncate(), pp.end.truncate());
            let ab = b - a;
            let t = if ab.length_squared() < 1e-12 {
                0.0
            } else {
                ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
            };
            let r = (pp.outer_mm / 2.0 + pp.insulation_mm) / 1000.0;
            (q.distance(a + ab * t) <= r + NEAR).then_some(e.id)
        });
        if let Some(pipe) = on_pipe {
            *p = attach(model, view, Some(pipe), q);
            continue;
        }
        let mut best: Option<(u8, ElementId)> = None;
        for e in model.iter() {
            let ElementKind::Wall(w) = &e.kind else {
                continue;
            };
            if w.level != level || w.is_arc() {
                continue;
            }
            let dir = w.direction();
            let (x, s) = ((q - w.start).dot(dir), (q - w.start).dot(dir.perp()));
            // its body, and where a joined corner carries it on
            let reach = w.thickness;
            if s.abs() > w.thickness / 2.0 + NEAR || x < -reach || x > w.length() + reach {
                continue;
            }
            let at_end = x.abs() < NEAR || (x - w.length()).abs() < NEAR;
            let inside = x > -NEAR && x < w.length() + NEAR;
            let score = if dir.perp().dot(u).abs() > 0.7 {
                3
            } else if at_end {
                2
            } else if inside {
                1
            } else {
                0
            };
            // what it was on already wins a tie
            let better = match best {
                None => true,
                Some((b, _)) => score > b || (score == b && p.host == Some(e.id)),
            };
            if better {
                best = Some((score, e.id));
            }
        }
        if let Some((_, wall)) = best {
            *p = attach(model, view, Some(wall), q);
        }
    }
    out
}

/// The door or window on `level` whose jamb plan point `q` stands at:
/// within its wall's thickness, at one of its sides to `near`.
pub fn jamb_at(model: &Model, level: ElementId, q: DVec2, near: f64) -> Option<ElementId> {
    model.iter().find_map(|e| {
        let ElementKind::Opening(o) = &e.kind else {
            return None;
        };
        let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
            return None;
        };
        if w.level != level || w.is_arc() {
            return None;
        }
        let d = w.direction();
        let (x, s) = ((q - w.start).dot(d), (q - w.start).dot(d.perp()));
        let at_jamb = (x - o.offset).abs() < near || (x - o.offset - o.width).abs() < near;
        (at_jamb && s.abs() <= w.thickness / 2.0 + near).then_some(e.id)
    })
}

/// Every linear dimension on a plan with points at a door's or window's
/// jamb bound to the wall (or to nothing), bound to the opening instead:
/// older drawings, so their dimensions follow the opening when it moves.
pub fn bind_jambs(model: &Model) -> Vec<(Element, Element)> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Dimension(d) = &e.kind else {
            continue;
        };
        if d.kind != DimensionKind::Linear {
            continue;
        }
        let Some(ElementKind::View(v)) = model.get(d.view).map(|e| &e.kind) else {
            continue;
        };
        let ViewKind::Plan { level, .. } = v.kind else {
            continue;
        };
        let mut now = d.clone();
        for p in now.points_mut() {
            let on_wall = p.host.is_none_or(|h| {
                matches!(model.get(h).map(|e| &e.kind), Some(ElementKind::Wall(_)))
            });
            if !on_wall {
                continue;
            }
            let Some(q) = resolve(model, v, p) else {
                continue;
            };
            if let Some(o) = jamb_at(model, level, q, 2e-3) {
                *p = attach(model, v, Some(o), q);
            } else if p.host.is_none() {
                // drawn to a stair's nosing before they bound to it
                let on_stair = model.iter().find_map(|e| match &e.kind {
                    ElementKind::Stair(s) if s.level == level => stair_point(model, e.id, s, q),
                    _ => None,
                });
                if let Some(h) = on_stair {
                    *p = h;
                }
            }
        }
        if now != *d {
            let mut after = e.clone();
            after.kind = ElementKind::Dimension(now);
            out.push((e.clone(), after));
        }
    }
    out
}

/// A linear dimension's stretches in order along its line: the two points
/// each measures between and where they stand on the measured line.
pub fn stretches(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
) -> Vec<(HostPoint, HostPoint, DVec2, DVec2)> {
    let (Some(a), Some(b)) = (resolve(model, view, &d.a), resolve(model, view, &d.b)) else {
        return vec![];
    };
    let Some((b2, _)) = squared(d.axis, a, b) else {
        return vec![];
    };
    if !d.is_chain() {
        return vec![(d.a, d.b, a, b2)];
    }
    let u = (b2 - a).normalize_or_zero();
    let mut marks: Vec<(f64, HostPoint)> = d
        .points()
        .filter_map(|p| Some(((resolve(model, view, p)? - a).dot(u), *p)))
        .collect();
    marks.sort_by(|x, y| x.0.total_cmp(&y.0));
    marks.dedup_by(|y, x| (y.0 - x.0).abs() < 1e-4);
    marks
        .windows(2)
        .map(|w| (w[0].1, w[1].1, a + u * w[0].0, a + u * w[1].0))
        .collect()
}

/// The stretches of chain `d` made equal (an EQ dimension): its two ends
/// stay, every point between moves what it stands on to an even share of
/// the whole. One transaction; an error where a point between stands on
/// nothing that can move.
pub fn equalised(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
) -> Result<creabim_core::Transaction, String> {
    let all = stretches(model, view, d);
    let n = all.len();
    if n < 2 {
        return Err("An EQ dimension is a chain of two stretches or more.".into());
    }
    let total: f64 = all.iter().map(|s| s.2.distance(s.3)).sum();
    let each = total / n as f64;
    let mut now = model.clone();
    let mut tx = creabim_core::Transaction::new("Equal stretches");
    for i in 0..n - 1 {
        let s = stretches(&now, view, d);
        let Some(&(_, hb, pa, pb)) = s.get(i) else {
            break;
        };
        if (pa.distance(pb) - each).abs() < 1e-6 {
            continue;
        }
        let prefer: Vec<ElementId> = hb.host.into_iter().collect();
        if prefer.is_empty() {
            return Err("A point between the ends stands on no element: nothing to move.".into());
        }
        let step = driven(&now, view, d, i, each, &prefer)?;
        step.apply(&mut now).map_err(|e| e.to_string())?;
        tx.ops.extend(step.ops);
    }
    Ok(tx)
}

/// Stretch `i` of the dimension `d` made `value` long (PilonDesigner's
/// riadiaca kóta): the element one of its ends is on moves, the one in
/// `prefer` (what is selected) if either is, else the one at its far end.
/// A door or window slides in its wall; a wall measured along itself is
/// made longer or shorter at that end; anything else moves bodily, with
/// what is joined to it.
/// The pipes in one straight line with pipe `id`, joined end to end, on
/// its level and in its system: what moves when it is dimensioned.
pub fn straight_run(model: &Model, id: ElementId) -> Vec<ElementId> {
    let pipes: Vec<(ElementId, &creabim_core::mep::Pipe)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) => Some((e.id, p)),
            _ => None,
        })
        .collect();
    let Some(first) = pipes.iter().find(|(i, _)| *i == id).map(|x| x.1) else {
        return vec![];
    };
    let dir = (first.end - first.start).normalize_or_zero();
    let mut run = vec![id];
    let mut i = 0;
    while i < run.len() {
        let Some(p) = pipes.iter().find(|(x, _)| *x == run[i]).map(|x| x.1) else {
            break;
        };
        for (oid, o) in &pipes {
            if run.contains(oid) || o.level != first.level || o.system != first.system {
                continue;
            }
            let od = (o.end - o.start).normalize_or_zero();
            if od.cross(dir).length() > 1e-3 {
                continue;
            }
            let touches = [p.start, p.end]
                .iter()
                .any(|a| a.distance(o.start) < 0.002 || a.distance(o.end) < 0.002);
            if touches {
                run.push(*oid);
            }
        }
        i += 1;
    }
    run
}

pub fn driven(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
    i: usize,
    value: f64,
    prefer: &[ElementId],
) -> Result<creabim_core::Transaction, String> {
    if !matches!(view.kind, ViewKind::Plan { .. } | ViewKind::Section { .. }) {
        return Err("A dimension moves what it measures in plans and sections only.".into());
    }
    if value <= 0.0 {
        return Err("Type a distance more than zero.".into());
    }
    let all = stretches(model, view, d);
    let (ha, hb, pa, pb) = *all.get(i).ok_or("It is gone.")?;
    let u = (pb - pa).normalize_or_zero();
    let delta = value - pa.distance(pb);
    if delta.abs() < 1e-7 {
        return Err("Already that far.".into());
    }
    if let (Some(id), true) = (ha.host, ha.host == hb.host) {
        if let Some(tx) = stair_driven(model, id, &ha, &hb, pa.distance(pb), value) {
            return tx;
        }
        return Err("Both ends are on the same element: change its size instead.".into());
    }
    let chosen = |h: &HostPoint| h.host.is_some_and(|id| prefer.contains(&id));
    // a pipe dimensioned from the building moves, never the wall
    let is_pipe = |h: &HostPoint| {
        h.host
            .and_then(|id| model.get(id))
            .is_some_and(|e| matches!(e.kind, ElementKind::Pipe(_)))
    };
    let (ha_pipe, hb_pipe) = (is_pipe(&ha), is_pipe(&hb));
    let take_b = if ha_pipe != hb_pipe {
        hb_pipe
    } else {
        chosen(&hb) || (!chosen(&ha) && hb.host.is_some())
    };
    let (p, other, by) = if take_b {
        (hb, ha, u * delta)
    } else if ha.host.is_some() {
        (ha, hb, -u * delta)
    } else {
        return Err("Neither end is on an element: nothing to move.".into());
    };
    let id = p.host.ok_or("It is gone.")?;
    let e = model.get(id).ok_or("It is gone.")?;
    let mut tx = creabim_core::Transaction::new("Set dimension");
    if let ViewKind::Section {
        start, end, depth, ..
    } = view.kind
    {
        return section_driven(
            model,
            e,
            other.host,
            by,
            SectionFrame::new(start, end, depth),
        );
    }
    match &e.kind {
        ElementKind::Opening(o) => {
            let ElementKind::Wall(w) = &model.get(o.host).ok_or("It is not in a wall.")?.kind
            else {
                return Err("It is not in a wall.".into());
            };
            let offset = o.offset + by.dot(w.opening_mid(o).1);
            if offset < -1e-9 || offset + o.width > w.length() + 1e-9 {
                return Err(format!("{} would run past the end of its wall.", e.name));
            }
            let mut now = e.clone();
            if let ElementKind::Opening(o) = &mut now.kind {
                o.offset = offset.max(0.0);
            }
            tx = tx.replace(e.clone(), now);
        }
        ElementKind::Wall(w) if w.direction().dot(u).abs() > 0.7 => {
            // measured along the wall: that end of it moves
            let dir = w.direction();
            let end = p.from_end || p.local.x > w.length() / 2.0;
            let mut now = e.clone();
            if let ElementKind::Wall(w) = &mut now.kind {
                if end {
                    w.end += dir * by.dot(dir);
                } else {
                    w.start += dir * by.dot(dir);
                }
                if w.start.distance(w.end) < 0.05 {
                    return Err(format!("{} would be left with no length.", e.name));
                }
            }
            let mut moved = vec![now];
            let follow = creabim_core::joins::follow(model, &mut moved);
            for n in moved {
                tx = tx.replace(e.clone(), n);
            }
            for (o, n) in follow {
                if Some(o.id) != other.host && o != n {
                    tx = tx.replace(o, n);
                }
            }
        }
        ElementKind::Pipe(_) => {
            // the pipe's straight run moves; what joins it stretches to
            // stay joined
            let run = straight_run(model, id);
            let shift = by.extend(0.0);
            let mut moved: Vec<creabim_core::Element> = run
                .iter()
                .filter_map(|r| {
                    let mut n = model.get(*r)?.clone();
                    if let ElementKind::Pipe(p) = &mut n.kind {
                        p.start += shift;
                        p.end += shift;
                    }
                    Some(n)
                })
                .collect();
            let follow = creabim_core::joins::follow(model, &mut moved);
            for n in moved {
                if let Some(o) = model.get(n.id) {
                    tx = tx.replace(o.clone(), n);
                }
            }
            for (o, n) in follow {
                if !run.contains(&o.id) && o != n {
                    tx = tx.replace(o, n);
                }
            }
        }
        _ => {
            let keep: std::collections::HashSet<ElementId> = other.host.into_iter().collect();
            let moved = creabim_core::holds::shift(model, id, by, &keep);
            if moved.is_empty() {
                return Err(format!("{} can not be moved by a dimension.", e.name));
            }
            for (o, n) in moved {
                tx = tx.replace(o, n);
            }
        }
    }
    Ok(tx)
}

/// Turn `id` about `pivot` by `degrees` counter-clockwise in a plan, as a
/// typed angle does (George 2026-12-07): a door or window turns its wall;
/// the walls joined to what turns follow it, those in `keep` stay as they
/// are.
pub fn turned_about(
    model: &Model,
    id: ElementId,
    pivot: DVec2,
    degrees: f64,
    keep: &std::collections::HashSet<ElementId>,
) -> Result<creabim_core::Transaction, String> {
    let e = model.get(id).ok_or("It is gone.")?;
    let e = match &e.kind {
        ElementKind::Opening(o) => model.get(o.host).ok_or("It is not in a wall.")?,
        _ => e,
    };
    if keep.contains(&e.id) {
        return Err("Both arms are on the same element: nothing to turn.".into());
    }
    let t = creabim_core::transform::Xform::Rotate {
        center: pivot,
        degrees,
    };
    let mut now = creabim_core::transform::transformed(model, e, &t)
        .ok_or_else(|| format!("{} can not be turned by a dimension.", e.name))?;
    if let (ElementKind::Wall(ow), ElementKind::Wall(nw)) = (&e.kind, &mut now.kind) {
        keep_ends_on_bodies(model, e.id, ow, nw);
    }
    let mut moved = vec![now];
    let follow = creabim_core::joins::follow(model, &mut moved);
    let mut tx = creabim_core::Transaction::new("Set angle");
    for n in moved {
        if let Some(o) = model.get(n.id) {
            tx = tx.replace(o.clone(), n);
        }
    }
    for (o, n) in follow {
        if !keep.contains(&o.id) && o != n {
            tx = tx.replace(o, n);
        }
    }
    Ok(tx)
}

/// A turned wall's ends that stood against another wall's side (a T)
/// run on or back along the turned wall to stand against it the same way
/// again, so no gap opens nor does the wall poke into the other.
fn keep_ends_on_bodies(model: &Model, id: ElementId, before: &Wall, after: &mut Wall) {
    if before.is_arc() || after.is_arc() {
        return;
    }
    let dir = after.direction();
    for at_end in [false, true] {
        let p = if at_end { before.end } else { before.start };
        // the other wall whose side the end is on, and how far off its
        // centre line (signed): its face, or its centre line
        let on = model
            .iter()
            .filter(|o| o.id != id)
            .filter_map(|o| match &o.kind {
                ElementKind::Wall(w) if w.level == before.level && !w.is_arc() => Some(w),
                _ => None,
            })
            .filter_map(|w| {
                let (d, len) = (w.direction(), w.length());
                if d.perp_dot(before.direction()).abs() < 1e-3 {
                    return None;
                }
                let u = (p - w.start).dot(d);
                let s = (p - w.start).dot(d.perp());
                let reach = w.thickness.max(before.thickness);
                (u > reach && u < len - reach && s.abs() <= w.thickness / 2.0 + 1e-3)
                    .then_some((w, s))
            })
            .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
        let Some((w, s)) = on else {
            continue;
        };
        // along the turned wall from its other end to that line again
        let from = if at_end { after.start } else { after.end };
        let way = if at_end { dir } else { -dir };
        let n = w.direction().perp();
        let den = way.dot(n);
        if den.abs() < 1e-6 {
            continue;
        }
        let t = (s - (from - w.start).dot(n)) / den;
        if t < 0.05 {
            continue;
        }
        if at_end {
            after.end = from + way * t;
        } else {
            after.start = from + way * t;
        }
    }
}

/// A typed angle (degrees) in a placed angle dimension in a plan: one arm
/// turns about the vertex to make it true (George 2026-12-07), the other
/// stays. As [`driven`] picks the end that moves: the arm on what is
/// selected (`prefer`), else the second arm's, else the first's.
pub fn angle_driven(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
    value: f64,
    prefer: &[ElementId],
) -> Result<creabim_core::Transaction, String> {
    if !matches!(view.kind, ViewKind::Plan { .. }) {
        return Err("An angle dimension turns what it measures in plans only.".into());
    }
    if d.kind != DimensionKind::Angular {
        return Err("It is not an angle dimension.".into());
    }
    if !(value > 0.0 && value < 360.0) {
        return Err("Type an angle more than 0° and less than 360°.".into());
    }
    let c =
        resolve(model, view, d.center.as_ref().ok_or("It has no vertex.")?).ok_or("It is gone.")?;
    let a = resolve(model, view, &d.a).ok_or("It is gone.")?;
    let b = resolve(model, view, &d.b).ok_or("It is gone.")?;
    let now = crate::annotation::sweep(c, a, b).to_degrees();
    let delta = value - now;
    if delta.abs() < 1e-6 {
        return Err("Already that angle.".into());
    }
    // what each arm stands on: a door or window counts as its wall
    let host = |p: &HostPoint| {
        p.host.map(|h| match model.get(h).map(|e| &e.kind) {
            Some(ElementKind::Opening(o)) => o.host,
            _ => h,
        })
    };
    let (ha, hb) = (host(&d.a), host(&d.b));
    if ha == hb {
        return Err(if ha.is_some() {
            "Both arms are on the same element: nothing to turn.".into()
        } else {
            "Neither arm is on an element: nothing to turn.".into()
        });
    }
    let chosen = |h: Option<ElementId>| h.is_some_and(|id| prefer.contains(&id));
    let take_b = chosen(hb) || (!chosen(ha) && hb.is_some());
    let (id, keep, by) = match (take_b, ha, hb) {
        (true, _, Some(b)) => (b, ha, delta),
        (false, Some(a), _) => (a, hb, -delta),
        _ => return Err("Neither arm is on an element: nothing to turn.".into()),
    };
    let keep: std::collections::HashSet<ElementId> = keep.into_iter().collect();
    turned_about(model, id, c, by, &keep)
}

/// [`driven`] in a section: `by` in the drawing, x along the section and
/// y up. A height moves the element up or down (a footing deeper, a
/// slab's top, an object, a column's base, a pipe's run); a distance
/// across moves it along the section line.
fn section_driven(
    model: &Model,
    e: &creabim_core::Element,
    other: Option<ElementId>,
    by: DVec2,
    f: SectionFrame,
) -> Result<creabim_core::Transaction, String> {
    let mut tx = creabim_core::Transaction::new("Set dimension");
    let mut now = e.clone();
    if by.y.abs() >= by.x.abs() {
        let dz = by.y;
        match &mut now.kind {
            ElementKind::Footing(x) => x.lift(dz),
            ElementKind::Slab(x) => x.top_offset += dz,
            ElementKind::Object(x) => x.offset += dz,
            ElementKind::Column(x) => x.base_offset += dz,
            ElementKind::Wall(x) => x.base_offset += dz,
            ElementKind::Pipe(_) => {
                let run = straight_run(model, e.id);
                let mut moved: Vec<creabim_core::Element> = run
                    .iter()
                    .filter_map(|r| {
                        let mut n = model.get(*r)?.clone();
                        if let ElementKind::Pipe(p) = &mut n.kind {
                            p.start.z += dz;
                            p.end.z += dz;
                        }
                        Some(n)
                    })
                    .collect();
                let follow = creabim_core::joins::follow(model, &mut moved);
                for n in moved {
                    if let Some(o) = model.get(n.id) {
                        tx = tx.replace(o.clone(), n);
                    }
                }
                for (o, n) in follow {
                    if !run.contains(&o.id) && o != n {
                        tx = tx.replace(o, n);
                    }
                }
                return Ok(tx);
            }
            _ => {
                return Err(format!(
                    "{} can not be moved up or down by a dimension.",
                    e.name
                ))
            }
        }
        return Ok(tx.replace(e.clone(), now));
    }
    let world = f.along * by.x;
    let keep: std::collections::HashSet<ElementId> = other.into_iter().collect();
    let moved = creabim_core::holds::shift(model, e.id, world, &keep);
    if moved.is_empty() {
        return Err(format!("{} can not be moved by a dimension.", e.name));
    }
    for (o, n) in moved {
        tx = tx.replace(o, n);
    }
    Ok(tx)
}

/// The door or window a stretch between two points on its jambs spans.
fn opening_between(
    model: &Model,
    a: &HostPoint,
    b: &HostPoint,
    len: f64,
) -> Option<(f64, Option<f64>)> {
    let h = a.host?;
    if b.host != Some(h) {
        return None;
    }
    let ElementKind::Opening(o) = &model.get(h)?.kind else {
        return None;
    };
    if (len - o.width).abs() > 1e-3 || !o.is_joinery() {
        return None;
    }
    Some((
        o.height,
        (o.kind == OpeningKind::Window).then_some(o.sill_from_floor(model)),
    ))
}

/// The door or window in a plan whose jambs a stretch from `a` to `b`
/// runs between, whatever the points are bound to (a wall's face, the
/// opening, nothing), as PilonDesigner finds it: both ends within the
/// wall's thickness, at its jambs to 15 mm.
pub fn opening_of_span(
    model: &Model,
    view: &View,
    a: DVec2,
    b: DVec2,
) -> Option<(f64, Option<f64>)> {
    let ViewKind::Plan { level, .. } = view.kind else {
        return None;
    };
    model.iter().find_map(|e| {
        let ElementKind::Opening(o) = &e.kind else {
            return None;
        };
        if !o.is_joinery() {
            return None;
        }
        let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
            return None;
        };
        if w.level != level {
            return None;
        }
        let u = (w.end - w.start).normalize_or_zero();
        let reach = w.thickness / 2.0 + 0.06;
        let (sa, sb) = ((a - w.start).dot(u), (b - w.start).dot(u));
        if (a - w.start).perp_dot(u).abs() > reach || (b - w.start).perp_dot(u).abs() > reach {
            return None;
        }
        let (lo, hi) = (sa.min(sb), sa.max(sb));
        ((lo - o.offset).abs() < 0.015 && (hi - o.offset - o.width).abs() < 0.015).then_some((
            o.height,
            (o.kind == OpeningKind::Window).then_some(o.sill_from_floor(model)),
        ))
    })
}

/// A plan dimension from jamb to jamb of one door or window (both ends on
/// it, as long as it is wide): its height, and a window's sill, to write
/// under the line (STN 01 3420).
pub fn opening_below(
    model: &Model,
    d: &creabim_core::Dimension,
    len: f64,
) -> Option<(f64, Option<f64>)> {
    let h = d.a.host?;
    if d.b.host != Some(h) {
        return None;
    }
    let ElementKind::Opening(o) = &model.get(h)?.kind else {
        return None;
    };
    if (len - o.width).abs() > 1e-3 || !o.is_joinery() {
        return None;
    }
    Some((
        o.height,
        (o.kind == OpeningKind::Window).then_some(o.sill_from_floor(model)),
    ))
}

/// A dimension's value as it is written in `units`.
pub fn dimension_text(units: &creabim_core::Units, a: DVec2, b: DVec2) -> String {
    units.dimension(a.distance(b))
}

/// A linear dimension from `a` to `b` measured along `axis`: where `b`
/// lands on the line through `a` that way, and the true points its
/// witness lines start from (none when aligned). None when the points
/// coincide along it, so there is nothing to measure.
pub fn squared(
    axis: creabim_core::DimAxis,
    a: DVec2,
    b: DVec2,
) -> Option<(DVec2, Option<[DVec2; 2]>)> {
    let u = axis.direction(a, b)?;
    if axis.is_aligned() {
        return (a.distance(b) > 1e-6).then_some((b, None));
    }
    let b2 = a + u * (b - a).dot(u);
    (a.distance(b2) > 1e-6).then_some((b2, Some([a, b])))
}

/// How an annotation with `style` and its own `color` looks.
pub fn look_of(model: &Model, style: Option<ElementId>, color: Option<[f32; 3]>) -> TextLook {
    creabim_core::text_style(model, style, color).into()
}

/// A dimension's look: its style's, its colour, and its own background.
fn dim_look(model: &Model, d: &creabim_core::Dimension) -> TextLook {
    let mut look = look_of(model, d.style, d.color);
    look.back |= d.back;
    look
}

/// A dimension about a centre (angle, radius, diameter, arc length) as a
/// drawing item, if its points can be drawn in the view.
fn measured(
    model: &Model,
    view: &View,
    id: ElementId,
    d: &creabim_core::Dimension,
) -> Option<PlanItem> {
    let c = resolve(model, view, d.center.as_ref()?)?;
    let a = resolve(model, view, &d.a)?;
    let b = resolve(model, view, &d.b)?;
    if c.distance(a) < 1e-6 {
        return None;
    }
    let shape = match d.kind {
        DimensionKind::Linear
        | DimensionKind::Spot
        | DimensionKind::Slope
        | DimensionKind::Edges => return None,
        DimensionKind::Angular => {
            if c.distance(b) < 1e-6 {
                return None;
            }
            Shape::Angle {
                vertex: c,
                a,
                b,
                radius: d.offset,
            }
        }
        DimensionKind::Radius | DimensionKind::Diameter => Shape::Radius {
            center: c,
            at: a,
            extra: d.offset,
            diameter: d.kind == DimensionKind::Diameter,
        },
        DimensionKind::ArcLength => Shape::ArcLength {
            center: c,
            a,
            b,
            offset: d.offset,
        },
    };
    Some(PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape,
            text: measure(
                &creabim_core::units::number_format(
                    model,
                    creabim_core::NumberKind::Dimensions,
                    d.format,
                )
                .units(&model.units()),
                d.kind,
                c,
                a,
                b,
            ),
            look: dim_look(model, d),
            mm: view.scale / 1000.0,
        }),
    })
}

/// A slope dimension as a drawing item, if its line can be drawn in the
/// view.
fn slope(
    model: &Model,
    view: &View,
    id: ElementId,
    d: &creabim_core::Dimension,
) -> Option<PlanItem> {
    let a = resolve(model, view, &d.a)?;
    let b = resolve(model, view, &d.b)?;
    if a.distance(b) < 1e-6 {
        return None;
    }
    let plan = matches!(view.kind, ViewKind::Plan { .. });
    // put on a pipe in a plan: the pipe's own fall, its arrow down it,
    // read afresh on every change of the pipe (George 2026-12-09)
    let on_pipe = plan
        .then(|| slope_pipe(model, view, [d.a.host, d.b.host], a, b))
        .flatten()
        .and_then(|(_, p)| pipe_slope(p, d.pattern.as_deref()))
        // on a sloped slab: the slab's fall along the dimension's line
        // (šikmá doska, George 2026-12-10)
        .or_else(|| {
            plan.then(|| slope_slab(model, view, [d.a.host, d.b.host], a, b))
                .flatten()
                .and_then(|(_, s)| slab_slope(s, a, b, d.pattern.as_deref()))
        });
    let (a, b, offset) = match on_pipe {
        Some((_, Some(down))) if (b - a).dot(down) < 0.0 => (b, a, -d.offset),
        _ => (a, b, d.offset),
    };
    Some(PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Slope { a, b, offset, plan },
            text: match on_pipe {
                Some((text, _)) => text,
                None => slope_reading(d.pattern.as_deref(), b - a, plan),
            },
            look: dim_look(model, d),
            mm: view.scale / 1000.0,
        }),
    })
}

/// The pipe a slope dimension in a plan is put on: the one either of its
/// points is kept on, else a pipe of the plan's level (not a riser) that
/// both its points lie on, within the pipe's half width and a millimetre
/// of paper; the nearest.
pub fn slope_pipe<'m>(
    model: &'m Model,
    view: &View,
    hosts: [Option<ElementId>; 2],
    a: DVec2,
    b: DVec2,
) -> Option<(ElementId, &'m creabim_core::mep::Pipe)> {
    let pipe = |id: ElementId| match &model.get(id)?.kind {
        ElementKind::Pipe(p) if !p.is_vertical() => Some((id, p)),
        _ => None,
    };
    if let Some(found) = hosts.into_iter().flatten().find_map(pipe) {
        return Some(found);
    }
    let ViewKind::Plan { level, .. } = view.kind else {
        return None;
    };
    let paper = view.scale / 1000.0;
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.level == level && !p.is_vertical() => {
                let (s, t) = (p.start.truncate(), p.end.truncate());
                let off = segment_distance(a, s, t).max(segment_distance(b, s, t));
                let reach = p.section_m().0 / 2.0 + p.insulation_mm / 1000.0 + paper;
                (off <= reach).then_some((off, e.id, p))
            }
            _ => None,
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, id, p)| (id, p))
}

/// What a slope dimension put on pipe `p` reads with `pattern` (its
/// format, `%` by default), and which way in the plan the pipe falls
/// (none when level); none when the pattern is the user's own text.
pub fn pipe_slope(
    p: &creabim_core::mep::Pipe,
    pattern: Option<&str>,
) -> Option<(String, Option<DVec2>)> {
    let format = creabim_core::annotation::slope_format(pattern)?;
    let along = (p.end - p.start).truncate();
    let fall = p.start.z - p.end.z;
    let text = creabim_core::annotation::slope_text(DVec2::new(along.length(), fall), Some(format));
    let down = (fall.abs() > 1e-9)
        .then(|| along.try_normalize())
        .flatten()
        .map(|u| if fall > 0.0 { u } else { -u });
    Some((text, down))
}

/// The sloped slab a slope dimension in a plan is put on: the one either
/// of its points is kept on, else a sloped slab of the plan's level whose
/// outline holds both its points.
pub fn slope_slab<'m>(
    model: &'m Model,
    view: &View,
    hosts: [Option<ElementId>; 2],
    a: DVec2,
    b: DVec2,
) -> Option<(ElementId, &'m creabim_core::Slab)> {
    let slab = |id: ElementId| match &model.get(id)?.kind {
        ElementKind::Slab(s) if s.slope.is_some() => Some((id, s)),
        _ => None,
    };
    if let Some(found) = hosts.into_iter().flatten().find_map(slab) {
        return Some(found);
    }
    let ViewKind::Plan { level, .. } = view.kind else {
        return None;
    };
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Slab(s)
            if s.level == level
                && s.slope.is_some()
                && [a, b]
                    .iter()
                    .all(|p| creabim_core::polygon::contains(&s.outline(), *p)) =>
        {
            Some((e.id, s))
        }
        _ => None,
    })
}

/// What a slope dimension from `a` to `b` on sloped slab `s` reads with
/// `pattern` (its format, `%` by default): the slab's fall along that
/// line, and which way in the plan it falls (none when level along it);
/// none when the pattern is the user's own text.
pub fn slab_slope(
    s: &creabim_core::Slab,
    a: DVec2,
    b: DVec2,
    pattern: Option<&str>,
) -> Option<(String, Option<DVec2>)> {
    let format = creabim_core::annotation::slope_format(pattern)?;
    let u = (b - a).try_normalize()?;
    let rise = s.slope?.g.dot(u);
    let text = creabim_core::annotation::slope_text(DVec2::new(1.0, rise), Some(format));
    let down = (rise.abs() > 1e-9).then_some(if rise > 0.0 { -u } else { u });
    Some((text, down))
}

fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// What a slope over the run `d` reads with `pattern`: in a plan, where
/// lines are level, only typed text (a format there reads `? %`).
pub fn slope_reading(pattern: Option<&str>, d: DVec2, plan: bool) -> String {
    let p = pattern.map(str::trim).unwrap_or("%");
    if plan && (p.is_empty() || creabim_core::annotation::SLOPE_FORMATS.contains(&p)) {
        return "? %".into();
    }
    creabim_core::annotation::slope_text(d, Some(p))
}

/// The height a spot level reads at `at`: in a section or elevation the
/// point's own height; in a plan the height of what it was put on (a
/// roof's face, a slab's top, the terrain, a stair's tread) at that very
/// point, or else the plan's level (a level marker).
pub fn spot_height(
    model: &Model,
    view: &View,
    d: &creabim_core::Dimension,
    at: DVec2,
) -> Option<f64> {
    match view.kind {
        ViewKind::Section { .. } => Some(at.y),
        ViewKind::Plan { level, .. } => {
            let elevation = |l: ElementId| model.level(l).map(|l| l.elevation);
            let host = d.a.host.filter(|h| model.get(*h).is_some());
            // the excavation plan: a trench's or a pit's bottom, else the
            // ground as it was
            if view.graphics.range.excavation {
                if let Some(z) = crate::excavplan::height(model, host, at) {
                    return Some(z);
                }
            }
            if let Some(z) = host.and_then(|h| surface_height(model, h, at)) {
                return Some(z);
            }
            match host.and_then(|h| model.get(h)).map(|e| &e.kind) {
                Some(ElementKind::Slab(s)) => Some(s.top(elevation(s.level)?)),
                _ => elevation(level),
            }
        }
        _ => None,
    }
}

/// Whether a spot level in a plan reads the surface of an element of this
/// kind: what is walked or built on, and seen from above also the tops
/// of walls, columns and the like. A floor plan's cut walls, columns,
/// doors and furniture are looked past, to the floor.
pub fn spot_reads(kind: &ElementKind, from_above: bool) -> bool {
    match kind {
        ElementKind::Slab(_)
        | ElementKind::Roof(_)
        | ElementKind::Stair(_)
        | ElementKind::Site(_)
        | ElementKind::Footing(_)
        | ElementKind::FreeMesh(_)
        | ElementKind::Beam(_) => true,
        ElementKind::Wall(_)
        | ElementKind::Column(_)
        | ElementKind::Object(_)
        | ElementKind::Railing(_)
        | ElementKind::Shaft(_) => from_above,
        _ => false,
    }
}

/// The height of `host`'s upper surface at plan point `p`: where a line
/// straight down from above it first meets it. None off its outline.
pub fn surface_height(model: &Model, host: ElementId, p: DVec2) -> Option<f64> {
    let scene = crate::scene::shared_scene(model);
    let top = scene
        .iter()
        .filter(|i| i.id == host)
        .filter_map(|i| i.mesh.bounds())
        .map(|(_, b)| b.z as f64)
        .reduce(f64::max)?;
    around(p)
        .filter_map(|q| hit_down(&scene, q, top + 1.0, &|i| i.id == host))
        .map(|(_, z)| z)
        .reduce(f64::max)
}

/// `p` and four points half a millimetre about it: a point snapped right
/// onto an edge (a ridge, an eave, a slab's rim) reads the top surface
/// there, though a line straight down its edge may slip past the faces.
fn around(p: DVec2) -> impl Iterator<Item = DVec2> {
    const R: f64 = 5e-4;
    [(0.0, 0.0), (R, 0.0), (-R, 0.0), (0.0, R), (0.0, -R)]
        .into_iter()
        .map(move |(x, y)| p + DVec2::new(x, y))
}

/// The element a plan's spot level clicked at `p` stands on, and its
/// height there: the first surface under `below` that a line down from
/// above meets, of the elements [`spot_reads`] takes. `below` is a floor
/// plan's cut, so it reads the floor, not a roof or the floor over it;
/// or the top of a roof or site plan's range.
pub fn surface_under(
    model: &Model,
    p: DVec2,
    below: f64,
    from_above: bool,
) -> Option<(ElementId, f64)> {
    let scene = crate::scene::shared_scene(model);
    let keep = |i: &crate::SceneItem| {
        !i.ghost
            && !i.is_lining()
            && model
                .get(i.id)
                .is_some_and(|e| spot_reads(&e.kind, from_above))
    };
    let top = scene
        .iter()
        .filter(|i| keep(i))
        .filter_map(|i| i.mesh.bounds())
        .map(|(_, b)| b.z as f64)
        .reduce(f64::max)?
        .max(below)
        + 1.0;
    around(p)
        .filter_map(|q| {
            let origin = glam::Vec3::new(q.x as f32, q.y as f32, top as f32);
            crate::pick::pick_all_items(&scene, origin, -glam::Vec3::Z, &keep)
                .into_iter()
                .map(|h| (h.id, top - h.t as f64))
                .find(|(_, z)| *z < below + 1e-4)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

/// Where a line down from height `from` at `p` first meets a drawn item
/// that `keep` takes (cutters and reveal linings are not drawn).
fn hit_down(
    scene: &[crate::SceneItem],
    p: DVec2,
    from: f64,
    keep: &dyn Fn(&crate::SceneItem) -> bool,
) -> Option<(ElementId, f64)> {
    let origin = glam::Vec3::new(p.x as f32, p.y as f32, from as f32);
    let hit = crate::pick::pick_items(scene, origin, -glam::Vec3::Z, &|i| {
        !i.ghost && !i.is_lining() && keep(i)
    })?;
    Some((hit.id, from - hit.t as f64))
}

/// What a plan's spot levels read under: the top of its range seen from
/// above (a roof or site plan, and whether it is one), else its cut plane,
/// so a roof over a floor plan is not what its spot levels read.
pub fn spot_from(model: &Model, view: &View) -> Option<(f64, bool)> {
    let ViewKind::Plan { level, cut_height } = view.kind else {
        return None;
    };
    if view.graphics.range.from_above {
        let (top, _) = crate::ranges::from_above_span(model, view, level, cut_height);
        return Some((top, true));
    }
    Some((model.level(level)?.elevation + cut_height, false))
}

/// A spot level as a drawing item, if it can be drawn in the view.
pub fn spot(
    model: &Model,
    view: &View,
    id: ElementId,
    d: &creabim_core::Dimension,
) -> Option<PlanItem> {
    let at = resolve(model, view, &d.a)?;
    let text_at = resolve(model, view, &d.b)?;
    let z = spot_height(model, view, d, at)?;
    let pattern = d
        .pattern
        .as_deref()
        .unwrap_or(creabim_core::annotation::SPOT_PATTERN);
    let plan = matches!(view.kind, ViewKind::Plan { .. });
    // a coordinate mark: the point's S-JTSK Y and X, with a cross on it
    let cross = plan && creabim_core::annotation::writes_coordinates(pattern);
    let text = creabim_core::annotation::spot_text(model, pattern, z);
    let text = if cross {
        creabim_core::annotation::coordinate_text(model, &text, at, z)
    } else {
        text
    };
    Some(PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Spot {
                at,
                text_at,
                plan,
                cross,
                short: d.short,
            },
            text,
            look: dim_look(model, d),
            mm: view.scale / 1000.0,
        }),
    })
}

/// The heights of `host`'s top and bottom edges at plan point `p`
/// (metres from ±0,000): where a line down from above first meets it and
/// where a line up from below does; off its outline (a point snapped
/// onto its rim) the top and bottom of the whole element.
pub fn edge_heights(model: &Model, host: ElementId, p: DVec2) -> Option<(f64, f64)> {
    let scene = crate::scene::shared_scene(model);
    let own = |i: &crate::SceneItem| i.id == host && !i.ghost && !i.is_lining();
    let (lo, hi) = scene
        .iter()
        .filter(|i| own(i))
        .filter_map(|i| i.mesh.bounds())
        .map(|(a, b)| (a.z as f64, b.z as f64))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
    let top = around(p)
        .filter_map(|q| hit_down(&scene, q, hi + 1.0, &own))
        .map(|(_, z)| z)
        .reduce(f64::max);
    let bottom = around(p)
        .filter_map(|q| {
            let origin = glam::Vec3::new(q.x as f32, q.y as f32, (lo - 1.0) as f32);
            crate::pick::pick_items(&scene, origin, glam::Vec3::Z, &own)
                .map(|h| lo - 1.0 + h.t as f64)
        })
        .reduce(f64::min);
    match (top, bottom) {
        (Some(t), Some(b)) if t >= b => Some((t, b)),
        _ => Some((hi, lo)),
    }
}

/// Whether a top/bottom edge level can be put on an element of this
/// kind: a construction or a pipe with a body.
pub fn edge_reads(kind: &ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Footing(_)
            | ElementKind::Wall(_)
            | ElementKind::Slab(_)
            | ElementKind::Beam(_)
            | ElementKind::Column(_)
            | ElementKind::Roof(_)
            | ElementKind::Stair(_)
            | ElementKind::Lift(_)
            | ElementKind::Escalator(_)
            | ElementKind::RetainingWall(_)
            | ElementKind::Fence(_)
            | ElementKind::Pipe(_)
            | ElementKind::Shaft(_)
            | ElementKind::Ceiling(_)
            | ElementKind::Object(_)
            | ElementKind::FreeMesh(_)
    )
}

/// The element a plan's top/bottom edge level clicked at `p` goes on:
/// the first one [`edge_reads`] takes that a line down from `below` (the
/// plan's cut, or the top of a roof or site plan's range) meets, a wall
/// cut by the plan included.
pub fn edge_host_under(model: &Model, p: DVec2, below: f64) -> Option<ElementId> {
    let scene = crate::scene::shared_scene(model);
    let keep = |i: &crate::SceneItem| {
        !i.ghost && !i.is_lining() && model.get(i.id).is_some_and(|e| edge_reads(&e.kind))
    };
    around(p).find_map(|q| {
        let origin = glam::Vec3::new(q.x as f32, q.y as f32, (below + 1e-3) as f32);
        crate::pick::pick_items(&scene, origin, -glam::Vec3::Z, &keep).map(|h| h.id)
    })
}

/// A top/bottom edge level as a drawing item: the edges of what it is
/// on, read live where its dot sits (George 2026-12-12). Plans only.
pub fn edges(
    model: &Model,
    view: &View,
    id: ElementId,
    d: &creabim_core::Dimension,
) -> Option<PlanItem> {
    if !matches!(view.kind, ViewKind::Plan { .. }) {
        return None;
    }
    let at = resolve(model, view, &d.a)?;
    let text_at = resolve(model, view, &d.b)?;
    let host = d.a.host.filter(|h| model.get(*h).is_some())?;
    let (top, bottom) = edge_heights(model, host, at)?;
    let mark = creabim_core::annotation::EdgeMark::of(d.pattern.as_deref());
    Some(PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Edges {
                at,
                text_at,
                leader: !d.short,
            },
            text: creabim_core::annotation::edges_text(model, mark, top, bottom),
            look: dim_look(model, d),
            mm: view.scale / 1000.0,
        }),
    })
}

/// A note as a drawing item; `leader` resolves its leader point.
pub fn note_item(
    model: &Model,
    id: ElementId,
    n: &Note,
    leader: Option<DVec2>,
    mm: f64,
) -> PlanItem {
    let mut look = look_of(model, n.style, n.color);
    look.back |= n.back;
    look.leader_end = n.leader_end.or(look.leader_end);
    if let Some(size) = n.size.filter(|s| *s > 0.0) {
        look.size = size;
    }
    PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Note {
                at: n.at,
                leader,
                elbow: leader.and(n.elbow),
                angle: n.angle.to_radians(),
            },
            text: crate::annotation::lay_out_note(&n.text, &look, n.width, n.markdown),
            look,
            mm,
        }),
    }
}

/// The sizes of the pipes the line from `a` to `b` crosses in the plan
/// of `level`, in order along it: the pipes drawn in the model (water,
/// heating, gas…) and the underfloor heating's; with `trade` only that
/// trade's pipes (George 2026-12-03: "pri podlahovke mi okotovalo aj
/// vodu", what one trade draws belongs to its drawings alone).
pub fn crossed_sizes(
    model: &Model,
    level: ElementId,
    a: DVec2,
    b: DVec2,
    trade: Option<creabim_core::viewmodes::Trade>,
) -> Vec<(f64, String)> {
    use creabim_core::viewmodes::Trade;
    let mut out = if trade.is_none_or(|t| t == Trade::Heating) {
        crate::heatplan::pipe_crossings(model, level, a, b)
    } else {
        vec![]
    };
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        // the underfloor heating's own pipes are written from its plan
        if p.level != level || p.is_vertical() || creabim_core::mep::is_ufh(e) {
            continue;
        }
        if trade.is_some_and(|t| Trade::of_system(p.kind()) != t) {
            continue;
        }
        if let Some((t, _)) =
            crate::heatplan::segment_cross(a, b, p.start.truncate(), p.end.truncate())
        {
            out.push((t, crate::mep::pipe_text(p)));
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0));
    out
}

/// Whose pipes a size line in `view` writes: one trade's drawing only
/// its own trade's; the coordination and the other drawings all.
pub fn label_trade(view: &View) -> Option<creabim_core::viewmodes::Trade> {
    let services = creabim_core::viewmodes::DisplayMode::of(view)
        == creabim_core::viewmodes::DisplayMode::Services;
    if services && !view.coordination {
        view.trade
    } else {
        None
    }
}

/// A size line drawn by hand across pipes (George 2026-11-30): the line,
/// a short slash on each pipe it crosses, and the sizes of those pipes,
/// each different one once, as they are now.
fn size_line(model: &Model, view: &View, id: ElementId, n: &Note) -> Vec<PlanItem> {
    let mm = view.scale / 1000.0;
    let (a, b) = (n.across[0], n.across[n.across.len() - 1]);
    let crossed = match view.kind {
        ViewKind::Plan { level, .. } => crossed_sizes(model, level, a, b, label_trade(view)),
        _ => vec![],
    };
    // the line starts at the first pipe it crosses, not before it
    // (George 2026-11-30: "na začiatku nech to nepresahuje")
    let start = crossed.first().map_or(a, |(t, _)| a + (b - a) * *t);
    let mut out = vec![PlanItem::Line {
        id,
        pen: crate::plan::Pen::Fine,
        a: start,
        b,
    }];
    let u = (b - a).normalize_or(DVec2::X);
    // the slash at 45° to the line, 2 mm on paper each way
    let slash = (u + u.perp()).normalize() * 1.5 * mm;
    let mut sizes: Vec<String> = vec![];
    for (t, size) in &crossed {
        let p = a + (b - a) * *t;
        out.push(PlanItem::Line {
            id,
            pen: crate::plan::Pen::Fine,
            a: p - slash,
            b: p + slash,
        });
        if !sizes.contains(size) {
            sizes.push(size.clone());
        }
    }
    let text = if sizes.is_empty() {
        n.text.clone()
    } else {
        sizes.join(", ")
    };
    let mut look = look_of(model, n.style, n.color);
    look.back |= n.back;
    if let Some(size) = n.size.filter(|s| *s > 0.0) {
        look.size = size;
    }
    // the line bends at its end to `at` and runs on under the text, the
    // text over it, level or upright (George 2026-11-30: "čiara nech sa
    // pekne zalomí pod text")
    let dir = DVec2::from_angle(n.angle.to_radians());
    let up = dir.perp();
    let long = (look.width(&text) + 2.0) * mm;
    if n.at.distance(b) > 1e-9 {
        out.push(PlanItem::Line {
            id,
            pen: crate::plan::Pen::Fine,
            a: b,
            b: n.at,
        });
    }
    out.push(PlanItem::Line {
        id,
        pen: crate::plan::Pen::Fine,
        a: n.at,
        b: n.at + dir * long,
    });
    out.push(PlanItem::Annotation {
        id,
        item: Box::new(Annotation {
            shape: Shape::Along {
                at: n.at + dir * (long / 2.0) + up * (look.size * 0.5 + 0.8) * mm,
                angle: n.angle.to_radians(),
            },
            text,
            look,
            mm,
        }),
    });
    out
}

/// The fields a note reads from the pipe its leader points at, as the
/// pipe is now (George 2026-12-16: a duct's size and velocity written by
/// the ordinary note, placed by hand): its size, the air's velocity in a
/// duct and its flow.
pub const PIPE_FIELDS: [&str; 3] = ["{Ø}", "{v}", "{Q}"];

/// What a note on a duct reads by default.
pub const DUCT_NOTE: &str = "{Ø}, v = {v}";

/// The note's text has a field to read from its pipe.
pub fn has_fields(text: &str) -> bool {
    PIPE_FIELDS.iter().any(|f| text.contains(f))
}

/// Each duct's air: its flow, m³/h, and velocity as drawn, m/s.
type AirOf = std::collections::HashMap<ElementId, (f64, f64)>;

/// The air in the supply and extract ducts, as the duct sizing works it
/// out with the project's heat loss settings (the rooms' air).
fn air_of(model: &Model) -> AirOf {
    let o = creabim_services::floorheat::heat_opts(model);
    let limits = creabim_services::ductsizing::Limits::default();
    ["VZP", "VZO"]
        .iter()
        .filter_map(|code| creabim_services::ductsizing::size(model, code, &o, limits))
        .flatten()
        .map(|r| (r.id, (r.flow_m3h, r.v_drawn)))
        .collect()
}

/// `text` with its fields read off pipe `host`; a field it cannot read
/// (no air worked out for the duct, not a pipe) reads "—".
pub fn fill_fields(model: &Model, text: &str, host: ElementId, air: &mut Option<AirOf>) -> String {
    let Some(ElementKind::Pipe(p)) = model.get(host).map(|e| &e.kind) else {
        return PIPE_FIELDS
            .iter()
            .fold(text.to_string(), |t, f| t.replace(f, "—"));
    };
    let comma = |v: f64, places: usize| format!("{v:.places$}").replace('.', ",");
    let whole = |v: f64| {
        if (v - v.round()).abs() < 0.05 {
            format!("{v:.0}")
        } else {
            comma(v, 1)
        }
    };
    let duct = matches!(p.system.as_str(), "VZP" | "VZO" | "VZC" | "VZE");
    let size = if duct {
        match p.height_mm {
            Some(h) => format!("{}/{}", whole(p.nominal_mm), whole(h)),
            None => format!("Ø{}", whole(p.nominal_mm)),
        }
    } else {
        crate::mep::pipe_text(p)
            .lines()
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let mut out = text.replace("{Ø}", &size);
    if out.contains("{v}") || out.contains("{Q}") {
        let a = if duct && matches!(p.system.as_str(), "VZP" | "VZO") {
            air.get_or_insert_with(|| air_of(model)).get(&host).copied()
        } else {
            None
        };
        let (v, q) = match a {
            Some((q, v)) => (format!("{} m/s", comma(v, 1)), format!("{q:.0} m3/h")),
            None => ("—".to_string(), "—".to_string()),
        };
        out = out.replace("{v}", &v).replace("{Q}", &q);
    }
    out
}

/// The notes written straight on a sheet, in paper millimetres.
pub fn sheet_notes(model: &Model, sheet: ElementId) -> Vec<PlanItem> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Note(n) if n.view == sheet => {
                Some(note_item(model, e.id, n, n.leader.map(|p| p.local), 1.0))
            }
            _ => None,
        })
        .collect()
}

/// The dimensions, tags, notes and detail components placed in a view,
/// and the boxes of the detail views called out from it, as drawing items.
pub fn annotations(model: &Model, view_id: ElementId, view: &View) -> Vec<PlanItem> {
    annotations_of(model, model, view_id, view)
}

/// [`annotations`] of a view that leaves elements out of `whole`: the
/// outer sills keep the numbers they have there, so a hidden wall doesn't
/// renumber them away from the table of sheet-metal items.
pub fn annotations_of(
    model: &Model,
    whole: &Model,
    view_id: ElementId,
    view: &View,
) -> Vec<PlanItem> {
    let Some(project) = Projector::of(model, view) else {
        return vec![];
    };
    let mut out = Vec::new();
    // a VZT plan writes each ventilated room's air under its tag (George
    // 2026-12-14), unless switched off for the plan or the room
    let vzt_plan = matches!(view.kind, ViewKind::Plan { .. })
        && view.trade == Some(creabim_core::viewmodes::Trade::Ventilation)
        && creabim_core::viewmodes::DisplayMode::of(view)
            == creabim_core::viewmodes::DisplayMode::Services
        && !view.room_air_off;
    let mut room_air: Option<std::collections::HashMap<ElementId, crate::vztlegend::RoomAir>> =
        None;
    // the air in every duct, worked out once for the notes reading it
    let mut air: Option<AirOf> = None;
    for e in model.iter() {
        match &e.kind {
            ElementKind::Detail(d) if d.view == view_id => {
                let mm = view.scale / 1000.0;
                if let creabim_core::DetailKind::Fill(f) = &d.kind {
                    let m = crate::detail::fill_material(model, f);
                    let mut items = crate::detail::fill_items(e.id, d, f, m, mm);
                    if crate::redraw::follows_style(d) {
                        crate::redraw::as_cut(&mut items, m);
                    }
                    out.append(&mut items);
                } else {
                    let look = creabim_core::styles::active_pack(model).membranes;
                    out.extend(crate::detail::detail_items(e.id, d, mm, look));
                }
            }
            ElementKind::View(v) => {
                if let Some(c) = v.callout.filter(|c| c.parent == view_id) {
                    let mm = view.scale / 1000.0;
                    match creabim_core::styles::active_pack(model).marker_parts() {
                        Some(parts) => {
                            // a detail called out of a section is ringed
                            let round = matches!(view.kind, ViewKind::Section { .. });
                            out.extend(crate::markers::callout(
                                e.id,
                                &crate::markers::number_of(model, e.id),
                                &crate::markers::sheet_ref(model, e.id),
                                c.lo,
                                c.hi,
                                round,
                                &parts,
                                mm,
                            ));
                        }
                        None => {
                            out.extend(crate::detail::callout_items(e.id, &e.name, c.lo, c.hi, mm))
                        }
                    }
                }
            }
            ElementKind::Dimension(d) if d.view == view_id && d.kind == DimensionKind::Spot => {
                out.extend(spot(model, view, e.id, d));
            }
            ElementKind::Dimension(d) if d.view == view_id && d.kind == DimensionKind::Edges => {
                out.extend(edges(model, view, e.id, d));
            }
            ElementKind::Dimension(d) if d.view == view_id && d.kind == DimensionKind::Slope => {
                out.extend(slope(model, view, e.id, d));
            }
            ElementKind::Dimension(d) if d.view == view_id && !d.kind.is_linear() => {
                out.extend(measured(model, view, e.id, d));
            }
            ElementKind::Note(n) if n.view == view_id && n.across.len() >= 2 => {
                out.extend(size_line(model, view, e.id, n));
            }
            ElementKind::Note(n) if n.view == view_id => {
                let leader = n.leader.and_then(|p| resolve(model, view, &p));
                // its fields read from the pipe its leader points at, as
                // it is now (George 2026-12-16: "pri zmene parametrov nech
                // sa anotácia automaticky zaktualizuje")
                match n
                    .leader
                    .and_then(|p| p.host)
                    .filter(|_| has_fields(&n.text))
                {
                    Some(host) => {
                        let mut live = n.clone();
                        live.text = fill_fields(model, &n.text, host, &mut air);
                        out.push(note_item(model, e.id, &live, leader, view.scale / 1000.0));
                    }
                    None => out.push(note_item(model, e.id, n, leader, view.scale / 1000.0)),
                }
            }
            ElementKind::Dimension(d) if d.view == view_id => {
                out.extend(linear_items(model, view, e.id, d));
            }
            ElementKind::Tag(t) if t.view == view_id => {
                // a penetration's label is drawn with its penetration, a
                // room's underfloor heating table by the heating plan
                if t.ufh || crate::tradepen::is_label_tag(model, t) {
                    continue;
                }
                let Some(c) = centre(model, t.host) else {
                    continue;
                };
                let centre = project.project(c);
                // a room's tag is its name, number and area, without a bubble
                if matches!(
                    model.get(t.host).map(|h| &h.kind),
                    Some(ElementKind::Room(_))
                ) {
                    // nor in a site or roof plan, which shows no rooms
                    if !view.shows_room_tags() || view.graphics.range.from_above {
                        continue;
                    }
                    let outline = match model.get(t.host).map(|h| &h.kind) {
                        Some(ElementKind::Room(r)) => {
                            creabim_core::room::shape_of(model, r).map(|s| {
                                s.outline
                                    .iter()
                                    .map(|p| project.project(p.extend(c.z)))
                                    .collect::<Vec<_>>()
                            })
                        }
                        _ => None,
                    };
                    // a trade's drawing tags its rooms as the
                    // architecture does (George 2026-11-23)
                    let look = {
                        let mut look = look_of(model, t.style, t.color);
                        look.back |= t.back;
                        look
                    };
                    let tag = room_tag_items(
                        model,
                        e.id,
                        t.host,
                        &t.fields,
                        centre + t.offset,
                        centre,
                        outline.as_deref(),
                        look,
                        view.scale / 1000.0,
                        creabim_core::styles::active_pack(model).room_tags,
                    );
                    let off = matches!(model.get(t.host).map(|h| &h.kind),
                        Some(ElementKind::Room(r)) if r.air_tag_off);
                    if vzt_plan && !off {
                        let air = room_air.get_or_insert_with(|| crate::vztlegend::room_air(model));
                        if let Some(a) = air.get(&t.host) {
                            let lines = a.lines();
                            if !lines.is_empty() {
                                let mm = view.scale / 1000.0;
                                // under the tag's lowest line, a line apart
                                let low = tag
                                    .iter()
                                    .filter_map(|it| match it {
                                        PlanItem::Annotation { item, .. } => {
                                            let n = item.text.split('\n').count() as f64;
                                            match item.shape {
                                                Shape::Note { at, .. } => Some(
                                                    at.y - (n - 1.0) * item.look.size * 1.5 * mm
                                                        - item.look.size * 0.5 * mm,
                                                ),
                                                _ => None,
                                            }
                                        }
                                        _ => None,
                                    })
                                    .fold(f64::INFINITY, f64::min);
                                let at = centre + t.offset;
                                let mut small = look;
                                small.size *= 0.8;
                                small.bold = false;
                                let step = small.size * 1.5 * mm;
                                let top = if low.is_finite() { low } else { at.y } - step * 0.6;
                                let n = lines.len() as f64;
                                let mid =
                                    DVec2::new(at.x, top - step * (n - 1.0) / 2.0 - step * 0.4);
                                out.extend(tag);
                                out.push(room_tag_item(e.id, lines.join("\n"), mid, small, mm));
                                continue;
                            }
                        }
                    }
                    out.extend(tag);
                    continue;
                }
                // no underside by a sloped member, though it was tagged
                // level (George 2026-11-26: on a rafter it says nothing)
                if t.underside && crate::framing::sloped(model, t.host) {
                    continue;
                }
                // a material tag reads the build-up (Annotate step 5)
                let own = t.is_custom();
                let figure = crate::excavplan::figure_of(whole, view, t);
                let (text, round) = if let Some(f) = &figure {
                    (f.level(model), false)
                } else if own || t.material {
                    tag_reads(model, t)
                } else if t.top {
                    // read where its leader ends (a gable's crown rises)
                    let at = t.end.map(|e| c.truncate() + e);
                    (crate::framing::top_text(model, t.host, at), false)
                } else if t.underside {
                    (crate::framing::underside_text(model, t.host), false)
                } else {
                    tag_text(model, t.host)
                };
                let TagLook {
                    look,
                    abbreviation,
                    radiator,
                } = tag_look(model, t);
                let mm = view.scale / 1000.0;
                // a door's or window's mark stands square to its wall, on
                // a straight leader
                let square = if t.material {
                    None
                } else {
                    tag_normal(model, view, t)
                };
                let (mut offset, elbow) = match square {
                    Some(n) => (n * t.offset.dot(n), None),
                    None => (t.offset, t.elbow.map(|p| centre + p)),
                };
                // a door's clear passage, written along its leader
                let passage = square.and_then(|_| match &model.get(t.host)?.kind {
                    ElementKind::Opening(o) => {
                        let (w, h) = creabim_core::joinery::clear_passage(o)?;
                        let ElementKind::Wall(wall) = &model.get(o.host)?.kind else {
                            return None;
                        };
                        let write = |m: f64| spaced(&format!("{:.0}", m * 1000.0));
                        // a fire door's rating goes under its height
                        let fire = o.door.as_ref().and_then(|d| d.fire.as_ref());
                        let under = match fire {
                            Some(f) => format!("{}\n{}", write(h), f.label()),
                            None => write(h),
                        };
                        // the way its leaf swings, and how far
                        let left = if o.faces_left(wall) { 1.0 } else { -1.0 };
                        // its widest leaf, and how far from the wall's
                        // middle the arcs reach, as the plan draws them
                        // (nothing swings in a garage door)
                        // nor in a sliding one, which may hang on the wall
                        let still = o.is_garage() || o.sliding().is_some();
                        let swing = if still { 0.0 } else { w };
                        let off = o.sliding().map_or(0.0, |_| 0.15);
                        let (leaf, reach) = leaf_reach(model, o, wall)
                            .unwrap_or((swing, wall.thickness / 2.0 + swing + off));
                        Some((write(w), under, wall.thickness / 2.0, left, leaf, reach))
                    }
                    _ => None,
                });
                let at = centre + offset;
                let radius = |text: &str| {
                    let o = tag_geometry(at, at, None, text, true, &look, mm).outline;
                    let (lo, hi) = o.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                        (lo.min(p.x), hi.max(p.x))
                    });
                    (hi - lo).max(0.0) / 2.0
                };
                // do numbers `long` on the leader fit between the wall
                // and the arc a leaf `leaf` wide sweeps, at its middle?
                let fits = |long: f64, leaf: f64| long + 3.0 * mm <= leaf * 0.85;
                // the leader is as long as the numbers on it need
                // and on the side the leaf swings to, the bubble stands
                // clear of the leaf and the arc it sweeps
                // unless it was dragged where it stands
                if let (Some(n), Some((tw, th, face, left, leaf, reach)), false) =
                    (square, &passage, t.placed)
                {
                    let long = th
                        .split('\n')
                        .chain([tw.as_str()])
                        .map(|t| look.width(t))
                        .fold(0.0, f64::max)
                        * mm;
                    let side = if t.offset.dot(n) < 0.0 { -n } else { n };
                    let mut need = face + long + 3.0 * mm + radius(&text);
                    if side.dot(n * *left) > 0.0 {
                        // the numbers inside the arc where they fit,
                        // else past the leaf
                        need = if fits(long, *leaf) {
                            need.max(reach + 1.5 * mm + radius(&text))
                        } else {
                            need + reach - face
                        };
                    }
                    if offset.length() < need {
                        offset = side * need;
                    }
                }
                let at = centre + offset;
                // no line back to a radiator or a site object (George
                // 2026-12-03: "nechcem tam tie odkazky")
                let free = radiator || abbreviation;
                let anchor = match square {
                    _ if free => at,
                    Some(_) => centre,
                    None => centre + t.end.unwrap_or(DVec2::ZERO),
                };
                let elbow = if free { None } else { elbow };
                let radius = |text: &str| {
                    let o = tag_geometry(at, at, None, text, true, &look, mm).outline;
                    let (lo, hi) = o.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
                        (lo.min(p.x), hi.max(p.x))
                    });
                    (hi - lo).max(0.0) / 2.0
                };
                // beside a window's mark and touching it, its outer sill's
                // for the list of sheet-metal work: K over its number in a
                // split circle
                if let (Some(n), Some(sill)) =
                    (square, creabim_core::joinery::outer_sill_of(whole, t.host))
                {
                    let mark = format!("{}\n{}", creabim_core::joinery::SILL_LETTER, sill.number);
                    let mut u = n.perp();
                    if u.x < -1e-6 || (u.x.abs() <= 1e-6 && u.y < 0.0) {
                        u = -u;
                    }
                    let beside = at + u * (radius(&text) + radius(&mark));
                    out.push(PlanItem::Tag {
                        id: e.id,
                        anchor: beside,
                        at: beside,
                        elbow: None,
                        text: mark,
                        round: true,
                        look,
                    });
                }
                // the width over the line, the height under it, midway
                // from the bubble to the wall's face
                if let Some((tw, th, face, left, leaf, reach)) = passage {
                    let d = anchor - at;
                    // a bubble dragged onto the door still points off
                    // its wall the side it was dragged to
                    let dir = match square {
                        Some(n) if d.length() < 1e-6 => {
                            if t.offset.dot(n) < 0.0 {
                                n
                            } else {
                                -n
                            }
                        }
                        _ => d.normalize_or_zero(),
                    };
                    let (angle, up) = crate::annotation::upright(dir.to_angle());
                    // beside the wall's face, as the office writes them
                    let long = th
                        .split('\n')
                        .chain([tw.as_str()])
                        .map(|t| look.width(t))
                        .fold(0.0, f64::max)
                        * mm;
                    // past the leaf where it swings to this side
                    let swung = square.is_some_and(|n| dir.dot(n * left) < 0.0);
                    let mut clear = if swung && !fits(long, leaf) {
                        reach - face
                    } else {
                        0.0
                    };
                    // a leader dragged short: the numbers between the wall
                    // and the bubble where they fit, else past the bubble
                    let gap = d.length() - radius(&text) - face;
                    if gap < clear + long + 3.0 * mm {
                        clear = 0.0;
                    }
                    let mid = if gap < long + 3.0 * mm {
                        at - dir * (radius(&text) + 1.5 * mm + long / 2.0)
                    } else {
                        anchor - dir * (face + clear + 1.5 * mm + long / 2.0)
                    };
                    let mut rows = vec![(tw, 1.0)];
                    rows.extend(
                        th.split('\n')
                            .enumerate()
                            .map(|(k, t)| (t.to_string(), -1.0 - 1.4 * k as f64)),
                    );
                    for (text, side) in rows {
                        out.push(PlanItem::Annotation {
                            id: e.id,
                            item: Box::new(Annotation {
                                shape: Shape::Along {
                                    at: mid + up * side * look.size * 0.75 * mm,
                                    angle,
                                },
                                text,
                                look,
                                mm,
                            }),
                        });
                    }
                }
                // a figure of the excavations: its number by the box
                if let Some(f) = &figure {
                    out.push(f.number_item(e.id, anchor, at, &text, &look, mm));
                }
                out.push(PlanItem::Tag {
                    id: e.id,
                    anchor,
                    at,
                    elbow,
                    text,
                    round,
                    look,
                });
            }
            _ => {}
        }
    }
    out
}

/// Where a dimension line `p` → `q` crosses the box `corners` (grown by
/// `pad`), as fractions of the way along it.
fn crossing(p: DVec2, q: DVec2, corners: &[DVec2], pad: f64) -> Option<[f64; 2]> {
    let lo = corners.iter().copied().reduce(DVec2::min)? - DVec2::splat(pad);
    let hi = corners.iter().copied().reduce(DVec2::max)? + DVec2::splat(pad);
    let d = q - p;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (o, v, a, b) in [(p.x, d.x, lo.x, hi.x), (p.y, d.y, lo.y, hi.y)] {
        if v.abs() < 1e-12 {
            if o < a || o > b {
                return None;
            }
            continue;
        }
        let (mut s0, mut s1) = ((a - o) / v, (b - o) / v);
        if s0 > s1 {
            std::mem::swap(&mut s0, &mut s1);
        }
        t0 = t0.max(s0);
        t1 = t1.min(s1);
    }
    (t1 - t0 > 1e-9).then_some([t0, t1])
}

/// Give each dimension whose style breaks at tags the gaps where the
/// tags' bubbles and the notes' text sit across its line; `mm` is drawing
/// units per paper mm.
pub fn break_dimensions(items: &mut [PlanItem], mm: f64) {
    let mut boxes: Vec<Vec<DVec2>> = Vec::new();
    for it in items.iter() {
        match it {
            PlanItem::Tag {
                anchor,
                at,
                elbow,
                text,
                round,
                look,
                ..
            } => boxes.push(tag_geometry(*anchor, *at, *elbow, text, *round, look, mm).outline),
            PlanItem::Annotation { item, .. } if matches!(item.shape, Shape::Note { .. }) => {
                boxes.extend(item.text_boxes().iter().map(|b| b.to_vec()))
            }
            _ => {}
        }
    }
    boxes.retain(|b| !b.is_empty());
    for it in items.iter_mut() {
        let PlanItem::Dimension {
            a,
            b,
            offset,
            look,
            breaks,
            ..
        } = it
        else {
            continue;
        };
        breaks.clear();
        if !look.breaks {
            continue;
        }
        let n = (*b - *a).normalize_or_zero().perp() * *offset;
        let (p, q) = (*a + n, *b + n);
        let mut gaps: Vec<[f64; 2]> = boxes
            .iter()
            .filter_map(|c| crossing(p, q, c, 0.8 * mm))
            .collect();
        gaps.sort_by(|x, y| x[0].total_cmp(&y[0]));
        for g in gaps {
            match breaks.last_mut() {
                Some(last) if g[0] <= last[1] => last[1] = last[1].max(g[1]),
                _ => breaks.push(g),
            }
        }
    }
}

impl DimensionGeometry {
    /// Leave the stretches `breaks` (fractions of the way from `pa` to
    /// `pb`, the dimension line's measured ends) out of its line.
    pub fn break_line(&mut self, breaks: &[[f64; 2]]) {
        if breaks.is_empty() || self.lines.is_empty() {
            return;
        }
        let (s, e) = self.lines[0];
        let (pa, pb) = self.ends_at;
        let len = pa.distance(pb);
        if len < 1e-12 {
            return;
        }
        let u = (pb - pa) / len;
        let t = |p: DVec2| (p - pa).dot(u) / len;
        let at = |f: f64| pa + (pb - pa) * f;
        let mut pieces = vec![];
        let mut from = t(s);
        for br in breaks {
            if br[0] > from {
                pieces.push((at(from), at(br[0].min(t(e)))));
            }
            from = from.max(br[1]);
        }
        if t(e) > from {
            pieces.push((at(from), e));
        }
        pieces.retain(|(p, q)| p.distance(*q) > 1e-9);
        self.lines.splice(0..1, pieces);
    }
}

/// Linework of a dimension, in drawing units; `mm` is drawing units per
/// paper millimetre, so ticks and gaps are a fixed size on paper.
pub struct DimensionGeometry {
    pub lines: Vec<(DVec2, DVec2)>,
    /// The ends of the dimension line: ticks (drawn heavier than the
    /// line), arrows, dots, as its style says.
    pub ends: Ends,
    pub text_at: DVec2,
    /// Text angle in radians, kept readable (never upside down).
    pub angle: f64,
    /// Where the dimension line meets its witness lines.
    pub ends_at: (DVec2, DVec2),
    /// Where text under the line goes, mirroring `text_at`.
    pub below_at: DVec2,
    /// The text covers what is under it.
    pub back: bool,
}

impl DimensionGeometry {
    /// The geometry with its text where `place` says and its witness
    /// lines as it says. Call before [`DimensionGeometry::break_line`].
    pub fn placed(mut self, place: &crate::plan::DimPlace, mm: f64) -> Self {
        if place.short {
            // 4.5 mm of witness line before the dimension line
            for (from, to) in self.lines.iter_mut().skip(1) {
                let d = *to - *from;
                let len = d.length();
                let keep = 6.0 * mm;
                if len > keep {
                    *from = *to - d / len * keep;
                }
            }
        }
        if place.shift != DVec2::ZERO {
            let (pa, pb) = self.ends_at;
            let mid = (pa + pb) / 2.0;
            let up = (self.text_at - mid).normalize_or_zero();
            let off = place.shift.dot(up);
            if place.leader && off.abs() > 1.0 * mm {
                // from the line to under the text
                let foot = self.text_at + place.shift - up * off.signum() * 1.2 * mm;
                self.lines.push((mid, foot));
            }
            self.text_at += place.shift;
            self.below_at += place.shift;
        }
        self.back = place.back;
        self
    }

    /// Corners of the patch behind `text` at `at` (see
    /// [`crate::plan::DimPlace::back`]).
    pub fn patch(&self, at: DVec2, text: &str, look: &TextLook, mm: f64) -> [DVec2; 4] {
        let dir = DVec2::from_angle(self.angle);
        let up = dir.perp();
        let w = (look.width(text) / 2.0 + 0.4) * mm;
        let h = (look.size * 0.5 + 0.25) * mm;
        [
            at - dir * w - up * h,
            at + dir * w - up * h,
            at + dir * w + up * h,
            at - dir * w + up * h,
        ]
    }
}

/// A linear dimension's linework: its line `offset` to the left of `a` →
/// `b`, witness lines back to the measured points (`witness` when they are
/// not `a` and `b`, as for a horizontal or vertical dimension), and its ends.
pub fn dimension_geometry(
    a: DVec2,
    b: DVec2,
    offset: f64,
    witness: Option<[DVec2; 2]>,
    look: &TextLook,
    mm: f64,
) -> DimensionGeometry {
    let u = (b - a).normalize_or_zero();
    let n = u.perp();
    let off = n * offset;
    let (pa, pb) = (a + off, b + off);
    let end = look.end.unwrap_or(Terminator::Tick);
    let run = if runs_past(end) { 1.5 * mm } else { 0.0 };
    let mut lines = vec![(pa - u * run, pb + u * run)];
    let [wa, wb] = witness.unwrap_or([a, b]);
    // witness lines from just off the measured points to just past the line
    for (from, to) in [(wa, pa), (wb, pb)] {
        let reach = (to - from).dot(n);
        if reach.abs() > 2.0 * mm {
            let s = n * reach.signum();
            lines.push((from + s * 1.0 * mm, to + s * 1.5 * mm));
        }
    }
    let mut ends = end_marks(end, pa, -u, look.end_size, mm);
    ends.extend(end_marks(end, pb, u, look.end_size, mm));
    let mut angle = u.to_angle();
    let mut up = n;
    if angle > std::f64::consts::FRAC_PI_2 + 1e-6 || angle <= -std::f64::consts::FRAC_PI_2 + 1e-6 {
        angle += std::f64::consts::PI;
        up = -n;
    }
    if angle > std::f64::consts::PI {
        angle -= std::f64::consts::TAU;
    }
    DimensionGeometry {
        lines,
        ends,
        // 1.8 mm off the line for the default 2.5 mm text
        text_at: (pa + pb) / 2.0 + up * (0.55 + look.size / 2.0) * mm,
        below_at: (pa + pb) / 2.0 - up * (0.55 + look.size / 2.0) * mm,
        angle,
        ends_at: (pa, pb),
        back: false,
    }
}

/// A tag's bubble and leader, in drawing units.
pub struct TagGeometry {
    pub outline: Vec<DVec2>,
    /// The outline is a closed shape, filled white under the text (else an
    /// underline, or nothing for text alone).
    pub closed: bool,
    /// The leader from the bubble's edge (through its elbow) to the host,
    /// as a polyline; empty when the tag sits on its host.
    pub leader: Vec<DVec2>,
    /// The mark at the leader's end: an arrow, a dot, or nothing.
    pub ends: Ends,
    /// Its text, a line at a time, where each is centred.
    pub texts: Vec<(DVec2, String)>,
    /// The line across a split circle, between its two lines of text.
    pub divider: Option<(DVec2, DVec2)>,
    /// The box filled white under text with no closed outline when its
    /// look has a background (a radiator's label, George 2026-11-28).
    pub patch: Option<Vec<DVec2>>,
}

/// Text height of tags and dimensions, paper mm.
pub const TEXT: f64 = 2.5;

/// A tag's outline of `shape` about `at`, its text half `half` wide and high.
fn tag_outline(shape: TagShape, at: DVec2, half: DVec2) -> (Vec<DVec2>, bool) {
    use std::f64::consts::{FRAC_PI_2, PI, TAU};
    let ring = |n: usize, r: DVec2, turn: f64| -> Vec<DVec2> {
        (0..n)
            .map(|i| {
                let t = turn + i as f64 / n as f64 * TAU;
                at + DVec2::new(t.cos() * r.x, t.sin() * r.y)
            })
            .collect()
    };
    // rounded corners: quarter circles of `r` inside a box `h`
    let rounded = |h: DVec2, r: f64| -> Vec<DVec2> {
        let r = r.min(h.x).min(h.y);
        let mut pts = vec![];
        for (k, c) in [
            DVec2::new(h.x - r, h.y - r),
            DVec2::new(-h.x + r, h.y - r),
            DVec2::new(-h.x + r, -h.y + r),
            DVec2::new(h.x - r, -h.y + r),
        ]
        .into_iter()
        .enumerate()
        {
            for i in 0..=6 {
                let t = k as f64 * FRAC_PI_2 + FRAC_PI_2 * i as f64 / 6.0;
                pts.push(at + c + DVec2::from_angle(t) * r);
            }
        }
        pts
    };
    let boxed = |h: DVec2| {
        vec![
            at - h,
            at + DVec2::new(h.x, -h.y),
            at + h,
            at + DVec2::new(-h.x, h.y),
        ]
    };
    match shape {
        TagShape::Auto | TagShape::Box => (boxed(half), true),
        TagShape::Circle => (ring(24, DVec2::splat(half.x.max(half.y)), 0.0), true),
        TagShape::RoundedBox => (rounded(half, half.y * 0.45), true),
        TagShape::Pill => (rounded(half + DVec2::X * half.y * 0.4, half.y), true),
        TagShape::Hexagon => {
            // flat top and bottom, points left and right
            let w = half.x + half.y * 0.6;
            (
                vec![
                    at + DVec2::new(w, 0.0),
                    at + DVec2::new(half.x, half.y),
                    at + DVec2::new(-half.x, half.y),
                    at + DVec2::new(-w, 0.0),
                    at + DVec2::new(-half.x, -half.y),
                    at + DVec2::new(half.x, -half.y),
                ],
                true,
            )
        }
        TagShape::Octagon => {
            let r = half.x.max(half.y) / (PI / 8.0).cos();
            (ring(8, DVec2::splat(r), PI / 8.0), true)
        }
        TagShape::Diamond => {
            let h = half * 1.45;
            (
                vec![
                    at + DVec2::new(h.x, 0.0),
                    at + DVec2::new(0.0, h.y),
                    at + DVec2::new(-h.x, 0.0),
                    at + DVec2::new(0.0, -h.y),
                ],
                true,
            )
        }
        TagShape::Underline => (
            vec![
                at + DVec2::new(-half.x, -half.y * 0.75),
                at + DVec2::new(half.x, -half.y * 0.75),
            ],
            false,
        ),
        TagShape::TextOnly => (vec![], false),
    }
}

/// A tag's outline and leader. `round` is the tag's usual shape (doors
/// and windows) when its style leaves the shape to the tag.
pub fn tag_geometry(
    anchor: DVec2,
    at: DVec2,
    elbow: Option<DVec2>,
    text: &str,
    round: bool,
    look: &TextLook,
    mm: f64,
) -> TagGeometry {
    // the default 2.5 mm text sits in a bubble 4.4 mm tall
    let k = look.size / TEXT;
    let shape = match (look.shape, round) {
        (TagShape::Auto, true) => TagShape::Circle,
        (s, _) => s,
    };
    // two lines in a circle (STN 01 3420's door mark: L or P over the
    // number) split by a line across its middle
    let rows: Vec<&str> = text.split('\n').collect();
    let split = rows.len() == 2 && shape == TagShape::Circle;
    let (half, texts, divider) = if split {
        let w = rows.iter().map(|r| look.width(r)).fold(0.0, f64::max);
        // the text rows sit where the circle is 0.88 of its width
        let r = ((w / 2.0 + 0.6 * k) / 0.88).max(3.4 * k) * mm;
        let dy = DVec2::new(0.0, 0.48 * r);
        (
            DVec2::splat(r),
            vec![
                (at + dy, rows[0].to_string()),
                (at - dy, rows[1].to_string()),
            ],
            Some((at - DVec2::new(r, 0.0), at + DVec2::new(r, 0.0))),
        )
    } else if rows.len() > 1 {
        // rows one under another, each centred
        let w = rows.iter().map(|r| look.width(r)).fold(0.0, f64::max);
        let pitch = 1.5 * look.size * mm;
        let top = (rows.len() - 1) as f64 * pitch / 2.0;
        (
            DVec2::new((w / 2.0 + 1.2 * k).max(2.2 * k) * mm, 2.2 * k * mm + top),
            rows.iter()
                .enumerate()
                .map(|(i, r)| (at + DVec2::new(0.0, top - i as f64 * pitch), r.to_string()))
                .collect(),
            None,
        )
    } else {
        (
            DVec2::new((look.width(text) / 2.0 + 1.2 * k).max(2.2 * k), 2.2 * k) * mm,
            vec![(at, text.to_string())],
            None,
        )
    };
    let (outline, closed) = tag_outline(shape, at, half);
    // a leader back to the host, from the edge of the bubble (or of the
    // text's box when there is no bubble), towards its elbow if it has one
    let first = elbow.unwrap_or(anchor);
    let d = first - at;
    let edge = if closed {
        outline.clone()
    } else {
        tag_outline(TagShape::Box, at, half).0
    };
    let mut t = 1.0f64;
    for i in 0..edge.len() {
        let (p, q) = (edge[i], edge[(i + 1) % edge.len()]);
        let e = q - p;
        let den = d.perp_dot(e);
        if den.abs() < 1e-18 {
            continue;
        }
        let s = (p - at).perp_dot(e) / den;
        let v = (p - at).perp_dot(d) / den;
        if s > 0.0 && (-1e-9..=1.0 + 1e-9).contains(&v) {
            t = t.min(s);
        }
    }
    let mut leader = vec![];
    if t < 1.0 && d.length() * (1.0 - t) > 1.0 * mm {
        leader.push(at + d * t);
        leader.extend(elbow);
        leader.push(anchor);
    } else if elbow.is_some() {
        // the elbow is inside the bubble: run straight on from it
        leader = vec![first, anchor];
    }
    leader.dedup_by(|a, b| a.distance(*b) < 1e-9);
    let mut ends = Ends::default();
    if let (Some(end), [.., from, tip]) = (look.leader_end, leader.as_slice()) {
        ends = end_marks(end, *tip, *tip - *from, look.end_size, mm);
    }
    if leader.len() < 2 {
        leader.clear();
    }
    let patch = (look.back && !closed).then(|| tag_outline(TagShape::Box, at, half).0);
    TagGeometry {
        patch,
        outline,
        closed,
        leader,
        ends,
        texts,
        divider,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_on_a_duct_reads_its_size_velocity_and_flow_live() {
        use creabim_core::{annotation::Note, Element, HostPoint, Transaction};
        use creabim_services::recuperation as rec;
        // the starter house with its heat recovery laid out
        let mut doc = creabim_core::Document::from_model(creabim_core::starter::starter_house());
        let ho = creabim_services::floorheat::heat_opts(doc.model());
        let d = rec::design(doc.model(), &ho, &rec::Opts::default());
        for c in &rec::objects(&d, &rec::Opts::default()) {
            let (tx, _) = creabim_core::objects::add_to_model(doc.model(), c);
            doc.commit(tx).unwrap();
        }
        let tx = rec::apply(doc.model(), &d, &rec::Opts::default());
        doc.commit(tx).unwrap();
        // an extract main (Spiro) and the plan of its storey
        let (pid, level) = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Pipe(p)
                    if p.system == "VZO" && p.pipe_type == "VZK" && !p.is_vertical() =>
                {
                    Some((e.id, p.level))
                }
                _ => None,
            })
            .unwrap();
        let view_id = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { level: l, .. } if l == level) => {
                    Some(e.id)
                }
                _ => None,
            })
            .unwrap();
        let mut n = Note::new(view_id, DVec2::new(1.0, 1.0), format!("{DUCT_NOTE}, {{Q}}"));
        n.leader = Some(HostPoint {
            host: Some(pid),
            ..HostPoint::free(DVec2::ZERO)
        });
        let note = Element::new("Note", ElementKind::Note(n));
        let nid = note.id;
        doc.commit(Transaction::new("note").insert(note)).unwrap();
        let shown = |doc: &creabim_core::Document| -> String {
            let ElementKind::View(view) = doc.model().get(view_id).unwrap().kind.clone() else {
                unreachable!()
            };
            annotations(doc.model(), view_id, &view)
                .iter()
                .find_map(|i| match i {
                    PlanItem::Annotation { id, item } if *id == nid => Some(item.text.clone()),
                    _ => None,
                })
                .unwrap()
        };
        let row = |doc: &creabim_core::Document| {
            creabim_services::ductsizing::size(doc.model(), "VZO", &ho, Default::default())
                .unwrap()
                .into_iter()
                .find(|r| r.id == pid)
                .unwrap()
        };
        let r = row(&doc);
        assert!(r.flow_m3h > 0.0);
        let want = |dn: f64, r: &creabim_services::ductsizing::Row| {
            format!(
                "Ø{dn:.0}, v = {} m/s, {:.0} m3/h",
                format!("{:.1}", r.v_drawn).replace('.', ","),
                r.flow_m3h
            )
        };
        let ElementKind::Pipe(p) = &doc.model().get(pid).unwrap().kind else {
            unreachable!()
        };
        assert_eq!(shown(&doc), want(p.nominal_mm, &r));
        // the duct made wider: the note follows (George 2026-12-16)
        doc.edit(pid, "wider", |e| {
            if let ElementKind::Pipe(p) = &mut e.kind {
                p.nominal_mm = 250.0;
                p.inner_mm = 250.0;
                p.outer_mm = 251.0;
            }
        })
        .unwrap();
        let r2 = row(&doc);
        assert!(r2.v_drawn < r.v_drawn);
        assert_eq!(shown(&doc), want(250.0, &r2));
        // a note not on a pipe keeps its braces as typed
        let mut doc2 = creabim_core::Document::from_model(doc.model().clone());
        doc2.edit(nid, "free", |e| {
            if let ElementKind::Note(n) = &mut e.kind {
                n.leader = None;
            }
        })
        .unwrap();
        assert!(shown(&doc2).contains("{Ø}"));
    }

    #[test]
    fn an_edge_level_reads_its_footing_live() {
        use creabim_core::{Element, Transaction};
        let mut m = creabim_core::sample::sample_house();
        let level = m.levels().next().unwrap().0.id;
        let z0 = m.level(level).unwrap().elevation;
        let mut f = creabim_core::footing::Footing::strip(
            level,
            DVec2::new(20.0, 0.0),
            DVec2::new(24.0, 0.0),
        );
        f.thickness = 0.7;
        let fe = Element::new("Strip footing", ElementKind::Footing(f.clone()));
        let fid = fe.id;
        Transaction::new("f").insert(fe).apply(&mut m).unwrap();
        let (view_id, view) = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::View(v) if matches!(v.kind, ViewKind::Plan { level: l, .. } if l == level) => {
                    Some((e.id, v.clone()))
                }
                _ => None,
            })
            .unwrap();
        // the footing is what a click on it finds, from the plan's cut
        let p = DVec2::new(22.0, 0.1);
        let (below, _) = spot_from(&m, &view).unwrap();
        assert_eq!(edge_host_under(&m, p, below), Some(fid));
        let (top, bottom) = edge_heights(&m, fid, p).unwrap();
        assert!((top - (z0 - f.below)).abs() < 1e-3, "{top}");
        assert!((bottom - (top - 0.7)).abs() < 1e-3, "{bottom}");
        let hp = attach(&m, &view, Some(fid), p);
        assert_eq!(hp.host, Some(fid));
        let b = attach(&m, &view, Some(fid), p + DVec2::new(1.0, 1.0));
        let d = creabim_core::Dimension::edges(view_id, hp, b, None);
        let de = Element::new("Edges", ElementKind::Dimension(d.clone()));
        let did = de.id;
        Transaction::new("d").insert(de).apply(&mut m).unwrap();
        let text = |m: &Model| match edges(m, &view, did, &d) {
            Some(PlanItem::Annotation { item, .. }) => item.text.clone(),
            _ => String::new(),
        };
        let want = creabim_core::annotation::edges_text(&m, Default::default(), top, bottom);
        assert_eq!(text(&m), want);
        assert!(
            want.starts_with("H.H.=\t") && want.contains("\nS.H.=\t"),
            "{want}"
        );
        // a deeper footing reads deeper, with no redrawing
        let mut e = m.get(fid).unwrap().clone();
        if let ElementKind::Footing(f) = &mut e.kind {
            f.thickness = 0.9;
        }
        let before = m.get(fid).unwrap().clone();
        Transaction::new("t")
            .replace(before, e)
            .apply(&mut m)
            .unwrap();
        let (_, b2) = edge_heights(&m, fid, p).unwrap();
        assert!((b2 - (top - 0.9)).abs() < 1e-3, "{b2}");
        assert!(text(&m).ends_with(&creabim_core::annotation::signed_level(b2)));
        // the box: two rows, the leader meeting it halfway up, a dot on
        // the footing; off, only the box
        let Some(PlanItem::Annotation { item, .. }) = edges(&m, &view, did, &d) else {
            panic!()
        };
        let mm = view.scale / 1000.0;
        let marks = item.marks(mm);
        assert_eq!(marks.texts.len(), 4);
        assert!(!marks.ends.fills.is_empty());
        let (corners, _) = item.edges_box(mm).unwrap();
        let at = resolve(&m, &view, &d.b).unwrap();
        assert!((corners[0].y + corners[2].y) / 2.0 - at.y < 1e-9);
        let mut bare = d.clone();
        bare.short = true;
        let Some(PlanItem::Annotation { item, .. }) = edges(&m, &view, did, &bare) else {
            panic!()
        };
        let marks = item.marks(mm);
        assert!(marks.ends.fills.is_empty());
        assert_eq!(marks.lines.len(), 2, "the frame and the line between rows");
    }

    #[test]
    fn thousands_stand_apart() {
        assert_eq!(spaced("900"), "900");
        assert_eq!(spaced("1970"), "1\u{a0}970");
        assert_eq!(spaced("12500"), "12\u{a0}500");
        assert_eq!(spaced("1.25"), "1.25");
        assert_eq!(spaced("+3.000"), "+3.000");
    }

    #[test]
    fn a_short_stretch_has_its_text_beside_it() {
        // a chain at 1:50 (0.05 m per paper mm): 2 m, 0.1 m, 2 m, 0.1 m
        let mm = 0.05;
        let id = ElementId::new();
        let stops = [0.0, 2.0, 2.1, 4.1, 4.2];
        let mut items: Vec<PlanItem> = stops
            .windows(2)
            .map(|w| PlanItem::Dimension {
                id,
                a: DVec2::new(w[0], 0.0),
                b: DVec2::new(w[1], 0.0),
                offset: 1.0,
                text: format!("{:.0}", (w[1] - w[0]) * 1000.0),
                look: TextLook::default(),
                witness: None,
                breaks: vec![],
                below: None,
                place: Default::default(),
            })
            .collect();
        place_dimension_texts(&mut items, mm);
        let place = |i: usize| match &items[i] {
            PlanItem::Dimension { place, .. } => *place,
            _ => unreachable!(),
        };
        // the long ones stay over their middle
        assert_eq!(place(0).shift, DVec2::ZERO);
        assert_eq!(place(2).shift, DVec2::ZERO);
        // the one inside goes beside it, over a neighbour with room
        let inner = place(1);
        assert!(inner.shift.x.abs() > 0.05 && inner.shift.y == 0.0 && !inner.leader);
        // the last past the chain's end
        assert!(place(3).shift.x > 0.05);
        // a text dragged by hand stays where it was put
        if let PlanItem::Dimension { place, .. } = &mut items[1] {
            *place = crate::plan::DimPlace {
                shift: DVec2::new(0.0, 0.3),
                manual: true,
                ..Default::default()
            };
        }
        place_dimension_texts(&mut items, mm);
        assert_eq!(place_of(&items[1]).shift, DVec2::new(0.0, 0.3));
        // three short ones in a row: the middle one has no room beside
        let stops = [0.0, 2.0, 2.1, 2.2, 2.3, 4.3];
        let mut items: Vec<PlanItem> = stops
            .windows(2)
            .map(|w| PlanItem::Dimension {
                id,
                a: DVec2::new(w[0], 0.0),
                b: DVec2::new(w[1], 0.0),
                offset: 1.0,
                text: "100".into(),
                look: TextLook::default(),
                witness: None,
                breaks: vec![],
                below: None,
                place: Default::default(),
            })
            .collect();
        place_dimension_texts(&mut items, mm);
        let mid = place_of(&items[2]);
        assert!(mid.leader && mid.shift.y > 0.0 && mid.shift.x == 0.0);
        // moved texts move with the geometry
        let g = dimension_geometry(DVec2::ZERO, DVec2::X, 1.0, None, &TextLook::default(), mm);
        let at = g.text_at;
        let g = g.placed(&mid, mm);
        assert_eq!(g.text_at, at + mid.shift);
        assert_eq!(g.lines.len(), 4, "the line, two witness lines, the leader");
    }

    fn place_of(it: &PlanItem) -> crate::plan::DimPlace {
        match it {
            PlanItem::Dimension { place, .. } => *place,
            _ => unreachable!(),
        }
    }
    use crate::section::view_drawing;
    use creabim_core::sample::sample_house;

    fn named(m: &Model, name: &str) -> ElementId {
        m.iter().find(|e| e.name == name).unwrap().id
    }

    #[test]
    fn a_material_tag_reads_the_layers_outside_to_inside() {
        // Annotate step 5: a layered wall reads one line a layer
        let m = creabim_core::starter::starter_house();
        let wall = m
            .iter()
            .find(|e| {
                matches!(e.kind, ElementKind::Wall(_))
                    && creabim_core::assembly_of(&m, e).is_some_and(|(_, a)| a.layers.len() > 1)
            })
            .expect("a layered wall");
        let (_, a) = creabim_core::assembly_of(&m, wall).unwrap();
        let text = material_text(&m, wall.id);
        assert_eq!(text.lines().count(), a.layers.len(), "{text}");
    }

    #[test]
    fn room_tags_show_the_fields_they_list() {
        let m = creabim_core::starter::starter_house();
        let study = named(&m, "Study");
        let text = |f: &[RoomField]| room_tag_text(&m, study, f);
        let area = RoomField::Area.value(&m, study);
        assert_eq!(text(&[]), format!("STUDY\n1.01  {area}"));
        assert_eq!(
            text(&[
                RoomField::Name,
                RoomField::Area,
                RoomField::FloorFinish,
                RoomField::Level
            ]),
            format!("STUDY\n{area}\nOak boards\nGround Floor")
        );
        // a field the room has nothing for is left out
        assert_eq!(text(&[RoomField::Department, RoomField::Number]), "1.01");
        // and the tag's own list is what its drawing writes
        let mut doc = creabim_core::Document::from_model(m.clone());
        let tag = m
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Tag(t) if t.host == study))
            .unwrap()
            .id;
        doc.edit(tag, "Fields", |e| {
            if let ElementKind::Tag(t) = &mut e.kind {
                t.fields = vec![RoomField::Name, RoomField::CeilingFinish];
            }
        })
        .unwrap();
        let ElementKind::Tag(t) = doc.model().get(tag).unwrap().kind.clone() else {
            unreachable!()
        };
        let ElementKind::View(view) = doc.model().get(t.view).unwrap().kind.clone() else {
            unreachable!()
        };
        let items = annotations(doc.model(), t.view, &view);
        let shown: Vec<String> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Annotation { id, item } if *id == tag => Some(item.text.clone()),
                _ => None,
            })
            .collect();
        let ceiling = RoomField::CeilingFinish.value(doc.model(), study);
        let want: Vec<String> = ["STUDY".to_string(), ceiling]
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect();
        assert_eq!(shown, want);
        // with no list, Stacked: the name in semibold, the area, the number small
        doc.edit(tag, "Fields", |e| {
            if let ElementKind::Tag(t) = &mut e.kind {
                t.fields = vec![];
            }
        })
        .unwrap();
        let items = annotations(doc.model(), t.view, &view);
        let lines: Vec<(String, f64, bool)> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Annotation { id, item } if *id == tag => {
                    Some((item.text.clone(), item.look.size, item.look.bold))
                }
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].0, "STUDY");
        assert!(lines[0].2);
        assert_eq!(lines[1].0, area);
        assert_eq!(lines[2].0, "1.01");
        assert!(lines[2].1 < lines[1].1 && lines[1].1 < lines[0].1);
    }

    #[test]
    fn dimensions_follow_their_walls() {
        let mut doc = creabim_core::Document::from_model(sample_house());
        let plan = named(doc.model(), "Ground Floor plan");
        let overall = |m: &Model| {
            view_drawing(m, plan)
                .unwrap()
                .items
                .into_iter()
                .filter_map(|i| match i {
                    PlanItem::Dimension { text, .. } => {
                        text.replace('\u{a0}', "").parse::<f64>().ok()
                    }
                    _ => None,
                })
                .fold(0.0, f64::max)
        };
        assert_eq!(overall(doc.model()), 10300.0);
        // stretch the house: move the east walls out by a metre
        for name in ["GF Wall 1", "GF Wall 2", "GF Wall 3"] {
            let id = named(doc.model(), name);
            doc.edit(id, "Stretch", |e| {
                if let ElementKind::Wall(w) = &mut e.kind {
                    for p in [&mut w.start, &mut w.end] {
                        if p.x > 9.0 {
                            p.x += 1.0;
                        }
                    }
                }
            })
            .unwrap();
        }
        assert_eq!(overall(doc.model()), 11300.0);
    }

    #[test]
    fn dimension_points_follow_the_masses_they_sit_on() {
        use creabim_core::transform::transformed;
        use creabim_core::{EditMesh, Element, FreeMesh, Transaction, Xform};
        let mut model = sample_house();
        let level = model.levels().next().unwrap().0.id;
        let mass = Element::new(
            "Mass",
            ElementKind::FreeMesh(FreeMesh::new(
                Some(level),
                DVec3::new(20.0, 5.0, 0.0),
                EditMesh::cuboid(DVec3::new(2.0, 4.0, 3.0)),
            )),
        );
        let id = mass.id;
        Transaction::new("Add mass")
            .insert(mass)
            .apply(&mut model)
            .unwrap();
        let plan = View::plan(level);
        let section = View::section(DVec2::new(15.0, 0.0), DVec2::new(25.0, 0.0), 20.0, true);
        // a plan corner and a section corner (top of the near face)
        let corner = DVec2::new(21.0, 7.0);
        let top = DVec2::new(6.0, 3.0);
        let in_plan = attach(&model, &plan, Some(id), corner);
        let in_section = attach(&model, &section, Some(id), top);
        assert_eq!(in_plan.host, Some(id));
        assert!(in_plan.body.is_some() && in_section.body.is_some());
        assert!(resolve(&model, &plan, &in_plan).unwrap().distance(corner) < 1e-9);
        assert!(
            resolve(&model, &section, &in_section)
                .unwrap()
                .distance(top)
                < 1e-9
        );
        // move the mass, then turn it a quarter about a point
        let moves = [
            Xform::Move(DVec3::new(1.0, -2.0, 0.5)),
            Xform::Rotate {
                center: DVec2::new(22.0, 5.0),
                degrees: 90.0,
            },
        ];
        let mut e = model.get(id).unwrap().clone();
        for t in &moves {
            e = transformed(&model, &e, t).unwrap();
        }
        let before = model.get(id).unwrap().clone();
        Transaction::new("Move mass")
            .replace(before, e)
            .apply(&mut model)
            .unwrap();
        let expect = moves.iter().fold(corner, |p, t| t.point2(p));
        let now = resolve(&model, &plan, &in_plan).unwrap();
        assert!(now.distance(expect) < 1e-9, "{now} vs {expect}");
        // the section point rose with the mass
        let now = resolve(&model, &section, &in_section).unwrap();
        assert!((now.y - 3.5).abs() < 1e-9, "{now}");
    }

    #[test]
    fn tags_read_marks_and_follow_doors() {
        let mut doc = creabim_core::Document::from_model(sample_house());
        let plan = named(doc.model(), "Ground Floor plan");
        let door = named(doc.model(), "Front Door");
        let tag_at = |m: &Model| {
            view_drawing(m, plan)
                .unwrap()
                .items
                .into_iter()
                .find_map(|i| match i {
                    // its leader's end, which follows the door (the text
                    // may be nudged clear of other lines)
                    PlanItem::Tag { anchor, text, .. } if text.ends_with("\nD01") => Some(anchor),
                    _ => None,
                })
                .expect("front door is tagged D01")
        };
        let before = tag_at(doc.model());
        doc.edit(door, "Move door", |e| {
            if let ElementKind::Opening(o) = &mut e.kind {
                o.offset += 2.0;
            }
        })
        .unwrap();
        let after = tag_at(doc.model());
        assert!((after.x - before.x - 2.0).abs() < 1e-9);
    }

    #[test]
    fn dimension_text_reads_upright() {
        let g = dimension_geometry(
            DVec2::new(0.0, 5.0),
            DVec2::ZERO,
            1.0,
            None,
            &TextLook::default(),
            0.1,
        );
        assert!(g.angle.abs() <= std::f64::consts::FRAC_PI_2 + 1e-9);
    }

    #[test]
    fn a_horizontal_dimension_measures_square_across() {
        use creabim_core::{DimAxis, Dimension, Element, Transaction};
        let mut doc = creabim_core::Document::from_model(sample_house());
        let plan = named(doc.model(), "Ground Floor plan");
        let (a, b) = (DVec2::new(1.0, 1.0), DVec2::new(1.47, 0.4));
        let mut d = Dimension::linear(plan, HostPoint::free(a), HostPoint::free(b), 0.5);
        d.axis = DimAxis::Horizontal;
        let e = Element::new("Dimension", ElementKind::Dimension(d));
        let id = e.id;
        doc.commit(Transaction::new("Add").insert(e)).unwrap();
        let item = view_drawing(doc.model(), plan)
            .unwrap()
            .items
            .into_iter()
            .find(|i| i.id() == id)
            .unwrap();
        let PlanItem::Dimension {
            a: pa,
            b: pb,
            text,
            witness,
            offset,
            look,
            ..
        } = item
        else {
            panic!("a linear dimension")
        };
        // 470 across, not the 760 along the diagonal
        assert_eq!(text, "470");
        assert!((pb - DVec2::new(1.47, 1.0)).length() < 1e-9 && pa == a);
        assert_eq!(witness, Some([a, b]));
        // the line is level, and the witness from the lower point reaches it
        let g = dimension_geometry(pa, pb, offset, witness, &look, 0.01);
        let (p, q) = g.lines[0];
        assert!((p.y - q.y).abs() < 1e-9);
        assert!(g.lines.iter().any(|(s, t)| (s.x - 1.47).abs() < 1e-9
            && (t.x - 1.47).abs() < 1e-9
            && s.y < 0.45
            && t.y > 1.5));
        // points level with each other measure nothing vertically
        assert!(squared(DimAxis::Vertical, a, DVec2::new(3.0, 1.0)).is_none());
    }

    #[test]
    fn styles_change_dimension_ends_and_tag_shapes() {
        let mut look = TextLook::default();
        let tick = dimension_geometry(DVec2::ZERO, DVec2::X * 3.0, 1.0, None, &look, 0.01);
        assert_eq!(tick.ends.heavy.len(), 2, "two ticks by default");
        look.end = Some(Terminator::Dot);
        let dots = dimension_geometry(DVec2::ZERO, DVec2::X * 3.0, 1.0, None, &look, 0.01);
        assert!(dots.ends.heavy.is_empty() && dots.ends.fills.len() == 2);
        // a tick.s line runs on past it; a dot.s or an arrow.s stops on its point
        assert!(tick.lines[0].0.x < 0.0);
        assert_eq!(dots.lines[0].0.x, 0.0);
        look.end = Some(Terminator::ArrowOpen);
        let open = dimension_geometry(DVec2::ZERO, DVec2::X * 3.0, 1.0, None, &look, 0.01);
        assert_eq!(open.lines[0].0.x, 0.0);
        assert_eq!(open.ends.thin.len(), 2);
        // every end draws something but None
        for t in Terminator::ALL {
            let e = end_marks(t, DVec2::ZERO, DVec2::X, 2.5, 0.01);
            let n = e.thin.len() + e.heavy.len() + e.fills.len();
            assert_eq!(n == 0, t == Terminator::None, "{t:?}");
        }
        // tags: shapes, and the leader leaving each from its edge
        let anchor = DVec2::new(0.0, -1.0);
        for shape in TagShape::ALL {
            look.shape = shape;
            let g = tag_geometry(anchor, DVec2::ZERO, None, "D01", false, &look, 0.01);
            assert_eq!(
                g.closed,
                !matches!(shape, TagShape::Underline | TagShape::TextOnly)
            );
            let [from, to] = g.leader[..] else {
                panic!("a leader to the far anchor")
            };
            assert_eq!(to, anchor);
            assert!(from.y < 0.0 && from.y > -0.05, "{shape:?} {from}");
        }
        look.shape = TagShape::Auto;
        let round = tag_geometry(anchor, DVec2::ZERO, None, "D01", true, &look, 0.01);
        assert_eq!(round.outline.len(), 24, "openings stay round");
    }

    #[test]
    fn a_size_line_in_one_trades_plan_writes_its_pipes_alone() {
        // George 2026-12-03: "pri podlahovke mi okotovalo aj vodu"
        use creabim_core::viewmodes::Trade;
        use creabim_core::{mep::Pipe, Element, Transaction};
        let mut m = sample_house();
        let level = m.levels().next().unwrap().0.id;
        let run = |system: &str, x: f64, outer: f64, inner: f64| {
            Element::new(
                "Pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: system.into(),
                    start: DVec3::new(x, 0.0, 0.3),
                    end: DVec3::new(x, 3.0, 0.3),
                    pipe_type: "HERZ".into(),
                    nominal_mm: outer,
                    outer_mm: outer,
                    inner_mm: inner,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        let mut t = Transaction::new("t");
        for e in [
            run("UKP", 1.0, 16.0, 12.0),
            run("SV", 1.2, 26.0, 20.0),
            run("TV", 1.4, 20.0, 14.0),
        ] {
            t = t.insert(e);
        }
        t.apply(&mut m).unwrap();
        let (a, b) = (DVec2::new(0.5, 1.5), DVec2::new(2.0, 1.5));
        let n = |tr| crossed_sizes(&m, level, a, b, tr).len();
        assert_eq!(n(None), 3, "the coordination writes every pipe");
        assert_eq!(n(Some(Trade::Heating)), 1, "the heating plan its own");
        assert_eq!(n(Some(Trade::Plumbing)), 2, "the plumbing plan water");
    }
}
