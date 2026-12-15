//! The drawing of a water meter shaft (George 2026-12-14: "nemáme ...
//! vodomernú šachtu"): its section A-A´ and plan, dimensioned, with the
//! meter assembly numbered and listed, as the office's ZTI.006 (VS) and
//! TP BVS 07/2025, Príloha č. 2 draw it, the levels where it is placed
//! and the conditions of TP BVS 07/2025 čl. VI.3 and VI.5 under it.
//!
//! The drawing is read off the placed shaft's own parts (its type, the
//! view's [`View::detail_of`](creabim_core::View::detail_of)) each time:
//! each part's outline seen across the shaft (the section) and from
//! above (the plan), the construction cut where the section's plane and
//! the plan's height pass through it, its hatch its material's. So a
//! shaft saved by an older version is drawn as it was modelled, and one
//! with two meter assemblies (Príloha č. 3) draws both.

use crate::cesspitdetail::{level_text, mm, Pen2, ABOVE, AXIS, CUT, EDGE, HEAD, TEXT, THIN, TITLE};
use crate::paper::Anchor;
#[cfg(test)]
use crate::plan::PlanItem;
use crate::plan::PlanView;
use creabim_core::objects::{hull, ObjectType};
use creabim_core::words::tr;
use creabim_core::{
    Element, ElementId, ElementKind, Hatch, Model, ScheduleCategory, Transaction, View,
};
use glam::{DVec2, DVec3};

/// Scale of a new drawing: 1:20, the valves still readable.
pub const SCALE: f64 = 20.0;

/// Is `key` a catalogue water meter shaft (one or two meters)?
pub fn is_shaft_key(key: &str) -> bool {
    key.trim_start_matches("starter/")
        .starts_with("site-water-meter-shaft")
}

/// Is `v` a shaft's drawing?
pub fn is_drawing(v: &View) -> bool {
    matches!(v.kind, creabim_core::ViewKind::Schedule { category, .. }
        if category == ScheduleCategory::ShaftDetail)
}

/// The placed shaft `id`: its type and where its own floor (the type's
/// zero, the gravel's underside) lies, m from ±0,000.
fn placed(model: &Model, id: ElementId) -> Option<(&ObjectType, f64)> {
    let e = model.get(id)?;
    let t = creabim_core::objects::type_of(model, e)?;
    if !is_shaft_key(t.catalogue.as_deref()?) {
        return None;
    }
    let base = creabim_core::objects::base_z(model, e)?;
    Some((t, base))
}

/// The water meter shafts placed in the model.
pub fn shafts(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Object(_)) && placed(model, e.id).is_some())
        .map(|e| e.id)
        .collect()
}

/// Shaft `id`'s name as its type's (one or two meters): the placed
/// one's own may be older than a change of its type.
fn name_of(model: &Model, id: ElementId) -> String {
    model
        .get(id)
        .and_then(|e| e.of_type.as_ref().and_then(|t| model.get(t.id)).or(Some(e)))
        .map_or(String::new(), |e| tr(&e.name))
}

/// The drawings made of shaft `id`.
pub fn views_of(model: &Model, id: ElementId) -> Vec<ElementId> {
    model
        .iter()
        .filter(
            |e| matches!(&e.kind, ElementKind::View(v) if is_drawing(v) && v.detail_of == Some(id)),
        )
        .map(|e| e.id)
        .collect()
}

/// A new drawing of shaft `id` (none when it is no water meter shaft),
/// named as the shaft (the sheet's title for the view hidden).
pub fn new_view(model: &Model, id: ElementId) -> Option<Element> {
    placed(model, id)?;
    let mut v = View::schedule(ScheduleCategory::ShaftDetail);
    v.scale = SCALE;
    v.detail_of = Some(id);
    v.sheet_title.hidden = true;
    Some(Element::new(name_of(model, id), ElementKind::View(v)))
}

/// The shafts placed, as a table (for the exports): type, inside, its
/// floor's and the ground's level.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let rows: Vec<Row> = shafts(model)
        .into_iter()
        .filter_map(|id| {
            let (t, base) = placed(model, id)?;
            let s = Shape::of(model, t);
            let e = model.get(id)?;
            Some(Row {
                id,
                cells: vec![
                    tr(&e.name),
                    s.inside_text(),
                    s.floor.map_or(String::new(), |z| level_text(base + z)),
                    level_text(base + s.ground),
                ],
                group: false,
            })
        })
        .collect();
    Schedule {
        category: ScheduleCategory::ShaftDetail,
        columns: vec![
            col("Type", 50.0, false),
            col("Inside size", 30.0, false),
            col("Floor level", 18.0, true),
            col("Ground level", 18.0, true),
        ],
        listed: rows.len(),
        rows,
        totals: vec![],
        above_totals: vec![],
    }
}

/// What a part of the shaft is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Role {
    /// The layers under it: gravel, lean concrete, sand.
    Bed,
    /// Its concrete: floor, walls, roof, riser.
    Shell,
    /// The cover and its frame.
    Cover,
    /// A step.
    Step,
    /// The pipes and the meter assembly.
    Fitting,
}

fn role(name: &str) -> Role {
    match name {
        "Gravel" | "Lean concrete" | "Sand bed" => Role::Bed,
        "Shaft floor" | "Shaft wall" | "Shaft roof" | "Concrete riser" => Role::Shell,
        "Cover frame" => Role::Cover,
        "Step" => Role::Step,
        n if n.starts_with("Cover ") => Role::Cover,
        _ => Role::Fitting,
    }
}

/// Small bits of the assembly not given a number of their own.
fn unnumbered(name: &str) -> bool {
    name.starts_with("Connection")
        || matches!(
            name,
            "Union nut" | "Valve bonnet" | "Handwheel" | "Drain valve" | "Water meter register"
        )
}

struct Part {
    name: String,
    role: Role,
    lo: DVec3,
    hi: DVec3,
    /// Its outline across the shaft (x, z) and from above (x, y).
    side: Vec<DVec2>,
    top: Vec<DVec2>,
    hatch: Hatch,
}

/// The shaft's parts and the sizes the dimensions take.
struct Shape {
    parts: Vec<Part>,
    lo: DVec3,
    hi: DVec3,
    /// Its walls' outer and inner faces along x and y.
    outer: Option<(DVec2, DVec2)>,
    inner: Option<(DVec2, DVec2)>,
    /// The floor's top, the roof's underside and top.
    floor: Option<f64>,
    roof: Option<(f64, f64)>,
    /// The opening of its cover.
    opening: Option<(DVec2, DVec2)>,
    ground: f64,
    /// The meter assemblies' axes: (y, z) each, the lowest first.
    axes: Vec<(f64, f64)>,
}

impl Shape {
    fn of(model: &Model, t: &ObjectType) -> Shape {
        let mut parts = vec![];
        for p in &t.parts {
            let v = &p.mesh.vertices;
            if v.is_empty() {
                continue;
            }
            let lo = v.iter().copied().fold(DVec3::splat(f64::MAX), DVec3::min);
            let hi = v.iter().copied().fold(DVec3::splat(f64::MIN), DVec3::max);
            let side = hull(&v.iter().map(|q| DVec2::new(q.x, q.z)).collect::<Vec<_>>());
            let top = hull(&v.iter().map(|q| DVec2::new(q.x, q.y)).collect::<Vec<_>>());
            let role = role(&p.name);
            let hatch = p
                .material
                .and_then(|m| match model.get(m).map(|e| &e.kind) {
                    Some(ElementKind::Material(m)) => Some(m.hatch),
                    _ => None,
                })
                .unwrap_or(match role {
                    Role::Bed => Hatch::Gravel,
                    Role::Shell => Hatch::Concrete,
                    _ => Hatch::Solid,
                });
            parts.push(Part {
                name: p.name.clone(),
                role,
                lo,
                hi,
                side,
                top,
                hatch,
            });
        }
        let lo = parts
            .iter()
            .map(|p| p.lo)
            .fold(DVec3::splat(f64::MAX), DVec3::min);
        let hi = parts
            .iter()
            .map(|p| p.hi)
            .fold(DVec3::splat(f64::MIN), DVec3::max);
        fn named<'a>(parts: &'a [Part], n: &'a str) -> impl Iterator<Item = &'a Part> {
            parts.iter().filter(move |p| p.name == n)
        }
        let floor_part = named(&parts, "Shaft floor").next();
        let outer = floor_part.map(|f| (f.lo.truncate(), f.hi.truncate()));
        // the inner faces: the walls' faces towards the middle
        let inner = outer.and_then(|(a, b)| {
            let mid = (a + b) / 2.0;
            let walls: Vec<&Part> = named(&parts, "Shaft wall").collect();
            let face = |lower: bool, x: bool| -> Option<f64> {
                walls
                    .iter()
                    .filter(|w| {
                        let (l, h) = if x {
                            (w.lo.x, w.hi.x)
                        } else {
                            (w.lo.y, w.hi.y)
                        };
                        let (ol, oh) = if x {
                            (w.lo.y, w.hi.y)
                        } else {
                            (w.lo.x, w.hi.x)
                        };
                        let m = if x { mid.y } else { mid.x };
                        // a wall across the middle, on that side
                        ol < m
                            && oh > m
                            && if lower {
                                h < if x { mid.x } else { mid.y }
                            } else {
                                l > if x { mid.x } else { mid.y }
                            }
                    })
                    .map(|w| {
                        let (l, h) = if x {
                            (w.lo.x, w.hi.x)
                        } else {
                            (w.lo.y, w.hi.y)
                        };
                        if lower {
                            h
                        } else {
                            l
                        }
                    })
                    .next()
            };
            Some((
                DVec2::new(face(true, true)?, face(true, false)?),
                DVec2::new(face(false, true)?, face(false, false)?),
            ))
        });
        let floor = floor_part.map(|f| f.hi.z);
        let roof = {
            let r: Vec<&Part> = named(&parts, "Shaft roof").collect();
            (!r.is_empty()).then(|| {
                (
                    r.iter().map(|p| p.lo.z).fold(f64::MAX, f64::min),
                    r.iter().map(|p| p.hi.z).fold(f64::MIN, f64::max),
                )
            })
        };
        let opening = parts
            .iter()
            .find(|p| p.role == Role::Cover && p.name != "Cover frame")
            .map(|c| (c.lo.truncate(), c.hi.truncate()));
        // each assembly's axis: the meters' (their centres)
        let mut axes: Vec<(f64, f64)> = parts
            .iter()
            .filter(|p| p.name.starts_with("Water meter DN"))
            .map(|p| ((p.lo.y + p.hi.y) / 2.0, (p.lo.z + p.hi.z) / 2.0))
            .collect();
        if axes.is_empty() {
            axes = parts
                .iter()
                .filter(|p| p.name.starts_with("Service pipe in"))
                .map(|p| ((p.lo.y + p.hi.y) / 2.0, (p.lo.z + p.hi.z) / 2.0))
                .collect();
        }
        axes.sort_by(|a, b| a.1.total_cmp(&b.1));
        Shape {
            ground: hi.z,
            parts,
            lo,
            hi,
            outer,
            inner,
            floor,
            roof,
            opening,
            axes,
        }
    }

    fn inside_text(&self) -> String {
        match (self.inner, self.floor, self.roof) {
            (Some((a, b)), Some(f), Some((r, _))) => {
                format!("{} × {} × {}", mm(b.x - a.x), mm(b.y - a.y), mm(r - f))
            }
            _ => String::new(),
        }
    }

    /// Where the section's plane passes: through the opening's middle
    /// (so the riser and the cover are cut), else the shaft's.
    fn cut_y(&self) -> f64 {
        match self.opening {
            Some((a, b)) => (a.y + b.y) / 2.0,
            None => (self.lo.y + self.hi.y) / 2.0,
        }
    }

    /// The plan's height: a metre over the floor, above the assembly,
    /// under the roof.
    fn cut_z(&self) -> f64 {
        let f = self.floor.unwrap_or(self.lo.z);
        let top = self.roof.map_or(self.hi.z, |r| r.0);
        (f + 1.0).min((f + top) / 2.0 + 0.3).min(top - 0.05)
    }

    /// The assembly's parts numbered for the list: each name once, in
    /// order along the pipe; how many of each.
    fn positions(&self) -> Vec<(String, usize, usize)> {
        let mut fit: Vec<(usize, &Part)> = self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, p)| p.role == Role::Fitting && !unnumbered(&p.name))
            .collect();
        fit.sort_by(|a, b| {
            let ca = (a.1.lo + a.1.hi) / 2.0;
            let cb = (b.1.lo + b.1.hi) / 2.0;
            ca.z.total_cmp(&cb.z).then(ca.x.total_cmp(&cb.x))
        });
        // the lowest assembly first, along the pipe; a name already
        // numbered counts once more
        let first_z = fit.first().map(|f| f.1.lo.z).unwrap_or(0.0);
        let mut row: Vec<(usize, &Part)> = fit.clone();
        row.sort_by(|a, b| {
            let ca = (a.1.lo + a.1.hi) / 2.0;
            let cb = (b.1.lo + b.1.hi) / 2.0;
            let la = (ca.z - first_z > 0.15) as u8;
            let lb = (cb.z - first_z > 0.15) as u8;
            la.cmp(&lb).then(ca.x.total_cmp(&cb.x))
        });
        let mut out: Vec<(String, usize, usize)> = vec![];
        for (i, p) in row {
            if let Some(o) = out.iter_mut().find(|o| o.0 == p.name) {
                o.2 += 1;
            } else {
                out.push((p.name.clone(), i, 1));
            }
        }
        out
    }
}

/// A chain of dimensions through `pts`, its line `offset` to their
/// left; a text longer than its stretch stands beside it, out past the
/// line on a leader, so the others keep their places.
fn chain(p: &mut Pen2, pts: &[(DVec2, String)], offset: f64) {
    for w in pts.windows(2) {
        let (a, b) = (w[0].0, w[1].0);
        let text = w[1].1.clone();
        let len = a.distance(b);
        let wide = text.chars().count() as f64 * 2.0 * 0.5 + 0.5;
        if len >= wide || len < 1e-9 {
            p.dim(a, b, offset, text);
            continue;
        }
        let dir = (b - a) / len;
        let out = DVec2::new(-dir.y, dir.x) * offset.signum();
        p.dim_placed(
            a,
            b,
            offset,
            text,
            out * 3.2 + dir * (len / 2.0 + wide / 2.0),
        );
    }
}

/// The drawing of view `view` in paper millimetres, its top left corner
/// at the origin.
pub fn drawing(view: ElementId, model: &Model) -> PlanView {
    let mut items = vec![];
    let mut p = Pen2 {
        items: &mut items,
        id: view,
    };
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return PlanView { items };
    };
    let Some((t, base)) = v.detail_of.and_then(|id| placed(model, id)) else {
        let name = model.get(view).map_or(String::new(), |e| e.name.clone());
        p.text(DVec2::ZERO, &name, TITLE, Anchor::Start);
        p.text(
            DVec2::new(0.0, -7.0),
            &tr("The shaft of this drawing is no longer in the model."),
            TEXT,
            Anchor::Start,
        );
        return PlanView { items };
    };
    let name = v.detail_of.map_or(String::new(), |id| name_of(model, id));
    let s = Shape::of(model, t);
    let k = 1000.0 / v.scale.max(1.0);
    p.text(DVec2::ZERO, &name, TITLE, Anchor::Start);
    p.text(
        DVec2::new(0.0, -6.0),
        &tr("Water meter shaft after TP BVS 07/2025 (čl. VI.3, VI.5, Príloha č. 1, 2 and 10), watertight concrete"),
        TEXT,
        Anchor::Start,
    );
    let scale = format!("M 1:{}", v.scale.round());
    let numbers = s.positions();
    let top = -40.0;
    p.text(
        DVec2::new(0.0, top + 22.0),
        &format!("{} A-A´", tr("SECTION")),
        HEAD,
        Anchor::Start,
    );
    p.text(DVec2::new(34.0, top + 22.0), &scale, TEXT, Anchor::Start);
    let (sec_right, sec_bottom) = section(&mut p, &s, base, k, top, &numbers);
    let px = sec_right + 16.0;
    p.text(DVec2::new(px, top + 22.0), &tr("PLAN"), HEAD, Anchor::Start);
    p.text(
        DVec2::new(px + 34.0, top + 22.0),
        &scale,
        TEXT,
        Anchor::Start,
    );
    let plan_bottom = plan(&mut p, &s, k, DVec2::new(px, top), &numbers);
    // the lists under the plan, beside the section
    let _ = sec_bottom;
    legend(&mut p, &s, &numbers, px, plan_bottom - 4.0);
    PlanView { items }
}

/// The section A-A´ across the shaft through its opening, looking at
/// the wall the assembly runs along, the ground at `top`: what the plane
/// cuts hatched, what lies behind it and the assembly seen, the
/// dimensions and levels. Its right edge and lowest y, mm.
fn section(
    p: &mut Pen2,
    s: &Shape,
    base: f64,
    k: f64,
    top: f64,
    numbers: &[(String, usize, usize)],
) -> (f64, f64) {
    let yc = s.cut_y();
    let x0 = s.lo.x;
    // the room on the left: the pipe's axis 0,6 m out and its level
    let left = 0.6 * k + 16.0;
    let at = |x: f64, z: f64| DVec2::new(left + (x - x0) * k, top - (s.ground - z) * k);
    let pts = |h: &[DVec2]| h.iter().map(|q| at(q.x, q.y)).collect::<Vec<_>>();
    let closed = |mut v: Vec<DVec2>| {
        if let Some(f) = v.first().copied() {
            v.push(f);
        }
        v
    };
    // behind the plane first, thin; then what it cuts, hatched, the
    // pieces of one material as one body without joints
    let mut cast: Vec<(Hatch, Vec<Vec<DVec2>>)> = vec![];
    for part in &s.parts {
        let cut = part.lo.y < yc && part.hi.y > yc;
        let behind = part.lo.y >= yc;
        match part.role {
            Role::Fitting => {}
            Role::Step if cut => {
                p.fill(pts(&part.side), part.hatch, None);
                p.lines(&closed(pts(&part.side)), EDGE);
            }
            _ if cut => {
                p.fill(pts(&part.side), part.hatch, None);
                match cast.iter_mut().find(|c| c.0 == part.hatch) {
                    Some(c) => c.1.push(pts(&part.side)),
                    None => cast.push((part.hatch, vec![pts(&part.side)])),
                }
            }
            _ if behind => p.lines(&closed(pts(&part.side)), THIN),
            _ => {}
        }
    }
    for (_, pieces) in &cast {
        crate::cesspitdetail::merged_outline(p, pieces, CUT);
    }
    // the meter assembly and the service pipe, seen (in front of the
    // plane, as TP BVS Príloha č. 2 draws them)
    for part in s.parts.iter().filter(|q| q.role == Role::Fitting) {
        let pen = if part.name.contains("pipe") {
            EDGE
        } else {
            THIN
        };
        p.lines(&closed(pts(&part.side)), pen);
    }
    // the pipes on outside, their axes
    for &(_, z) in &s.axes {
        p.line(at(s.lo.x - 0.6, z), at(s.lo.x, z), AXIS);
        p.line(at(s.hi.x, z), at(s.hi.x + 0.6, z), AXIS);
    }
    // the ground either side of the cover, its strip of hatch
    let (fx0, fx1) = s
        .parts
        .iter()
        .filter(|q| q.role == Role::Cover)
        .fold((f64::MAX, f64::MIN), |(a, b), q| {
            (a.min(q.lo.x), b.max(q.hi.x))
        });
    let (fx0, fx1) = if fx0 < fx1 { (fx0, fx1) } else { (x0, x0) };
    for (g0, g1) in [(s.lo.x - 0.6, fx0), (fx1, s.hi.x + 0.6)] {
        if g1 - g0 < 1e-6 {
            continue;
        }
        p.line(at(g0, s.ground), at(g1, s.ground), EDGE);
        p.fill(
            vec![
                at(g0, s.ground),
                at(g1, s.ground),
                at(g1, s.ground) - DVec2::new(0.0, 2.5),
                at(g0, s.ground) - DVec2::new(0.0, 2.5),
            ],
            Hatch::Ground,
            None,
        );
    }
    // the numbers of the assembly over it, leaders down to each part
    bubbles(
        p,
        s,
        numbers,
        |q| at(q.x, q.y),
        |part| part.side.clone(),
        true,
    );
    // the lengths under it: the walls and inside, and over all
    let bottom_y = at(x0, s.lo.z).y;
    if let (Some((oa, ob)), Some((ia, ib))) = (s.outer, s.inner) {
        let z = s.lo.z;
        chain(
            p,
            &[
                (at(oa.x, z), String::new()),
                (at(ia.x, z), mm(ia.x - oa.x)),
                (at(ib.x, z), mm(ib.x - ia.x)),
                (at(ob.x, z), mm(ob.x - ib.x)),
            ],
            -6.0,
        );
        p.dim(at(oa.x, z), at(ob.x, z), -13.0, mm(ob.x - oa.x));
    }
    p.dim(
        at(s.lo.x, s.lo.z),
        at(s.hi.x, s.lo.z),
        -20.0,
        mm(s.hi.x - s.lo.x),
    );
    // the heights on the right: the bed's layers, floor, inside, roof,
    // riser and cover to the ground
    let mut zs: Vec<f64> = vec![s.lo.z];
    for part in &s.parts {
        if matches!(part.role, Role::Bed) || part.name == "Shaft floor" {
            zs.push(part.hi.z);
        }
    }
    if let Some((r0, r1)) = s.roof {
        zs.push(r0);
        zs.push(r1);
    }
    zs.push(s.ground);
    zs.sort_by(f64::total_cmp);
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let xr = s.hi.x;
    let mut heights = vec![(at(xr, zs[0]), String::new())];
    for w in zs.windows(2) {
        heights.push((at(xr, w[1]), mm(w[1] - w[0])));
    }
    chain(p, &heights, -6.0);
    p.dim(
        at(xr, s.lo.z),
        at(xr, s.ground),
        -14.0,
        mm(s.ground - s.lo.z),
    );
    // the assemblies' axes over the floor, on the left
    if let (Some(f), Some((oa, _))) = (s.floor, s.outer) {
        let mut row = vec![(at(oa.x, f), String::new())];
        let mut last = f;
        for &(_, z) in &s.axes {
            row.push((at(oa.x, z), mm(z - last)));
            last = z;
        }
        if row.len() > 1 {
            chain(p, &row, 8.0);
        }
    }
    // the levels from ±0,000: the ground, the floor, the assemblies,
    // the bed's underside
    let right = at(xr, 0.0).x + 34.0;
    let mut marks = vec![s.ground, s.lo.z];
    if let Some(f) = s.floor {
        marks.push(f);
    }
    for z in marks {
        let y = at(xr, z).y;
        p.level(DVec2::new(right, y), -12.0, base + z);
        p.line(
            DVec2::new(at(xr, 0.0).x, y),
            DVec2::new(right - 12.0, y),
            THIN,
        );
    }
    for &(_, z) in &s.axes {
        p.level(at(s.lo.x - 0.6, z) - DVec2::new(1.0, 0.0), -12.0, base + z);
    }
    (right + 4.0, bottom_y - 26.0)
}

/// The plan cut a metre over the floor: the walls hatched, the floor,
/// steps and assembly seen, the opening and cover above dashed, the
/// section line A-A´, the dimensions. Its lowest y, mm.
fn plan(p: &mut Pen2, s: &Shape, k: f64, o: DVec2, numbers: &[(String, usize, usize)]) -> f64 {
    let zc = s.cut_z();
    let x0 = s.lo.x;
    let left = 14.0 + 0.6 * k;
    let at = |x: f64, y: f64| DVec2::new(o.x + left + (x - x0) * k, o.y - (s.hi.y - y) * k);
    let pts = |h: &[DVec2]| h.iter().map(|q| at(q.x, q.y)).collect::<Vec<_>>();
    let closed = |mut v: Vec<DVec2>| {
        if let Some(f) = v.first().copied() {
            v.push(f);
        }
        v
    };
    let floor = s.floor.unwrap_or(s.lo.z);
    let mut cast: Vec<Vec<DVec2>> = vec![];
    for part in &s.parts {
        let cut = part.lo.z < zc && part.hi.z > zc;
        match part.role {
            // the bed lies under the floor: not seen
            Role::Bed => {}
            Role::Step if cut => {
                p.fill(pts(&part.top), part.hatch, None);
                p.lines(&closed(pts(&part.top)), EDGE);
            }
            Role::Shell if cut => {
                p.fill(pts(&part.top), part.hatch, None);
                cast.push(pts(&part.top));
            }
            Role::Shell if part.hi.z <= zc && part.hi.z > floor - 1e-6 => {
                p.lines(&closed(pts(&part.top)), THIN)
            }
            Role::Step if part.hi.z <= zc => p.lines(&closed(pts(&part.top)), THIN),
            // the cover over the cut, dashed
            Role::Cover if part.name != "Cover frame" => p.lines(&closed(pts(&part.top)), ABOVE),
            Role::Fitting if part.hi.z <= zc => {
                let pen = if part.name.contains("pipe") {
                    EDGE
                } else {
                    THIN
                };
                p.lines(&closed(pts(&part.top)), pen);
            }
            _ => {}
        }
    }
    crate::cesspitdetail::merged_outline(p, &cast, CUT);
    // the pipe on outside, its axis
    for &(y, _) in &s.axes {
        p.line(at(s.lo.x - 0.6, y), at(s.lo.x, y), AXIS);
        p.line(at(s.hi.x, y), at(s.hi.x + 0.6, y), AXIS);
    }
    // the section line A-A´ through the opening, looking at the back
    let yc = s.cut_y();
    let (ea, eb) = (
        at(s.lo.x, yc) - DVec2::new(8.0, 0.0),
        at(s.hi.x, yc) + DVec2::new(8.0, 0.0),
    );
    p.line(ea, ea + DVec2::new(6.0, 0.0), CUT);
    p.line(eb - DVec2::new(6.0, 0.0), eb, CUT);
    p.line(ea + DVec2::new(6.0, 0.0), eb - DVec2::new(6.0, 0.0), AXIS);
    for e in [ea + DVec2::new(1.0, 0.0), eb - DVec2::new(1.0, 0.0)] {
        // its arrow towards the wall seen
        p.lines(
            &[
                e,
                e + DVec2::new(0.0, 4.0),
                e + DVec2::new(-0.9, 2.6),
                e + DVec2::new(0.9, 2.6),
                e + DVec2::new(0.0, 4.0),
            ],
            THIN,
        );
    }
    p.text(ea + DVec2::new(-1.5, -4.5), "A", HEAD, Anchor::Start);
    p.text(eb + DVec2::new(1.5, -4.5), "A´", HEAD, Anchor::End);
    // (the assembly's numbers stand in the section only)
    let _ = numbers;
    // the dimensions: walls and inside along x under it and along y on
    // the right; the opening over it; the pipe from the front's inner
    // face on the left
    let ylo = s.lo.y;
    if let (Some((oa, ob)), Some((ia, ib))) = (s.outer, s.inner) {
        let yb = oa.y;
        chain(
            p,
            &[
                (at(oa.x, yb), String::new()),
                (at(ia.x, yb), mm(ia.x - oa.x)),
                (at(ib.x, yb), mm(ib.x - ia.x)),
                (at(ob.x, yb), mm(ob.x - ib.x)),
            ],
            -12.0,
        );
        p.dim(at(oa.x, yb), at(ob.x, yb), -19.0, mm(ob.x - oa.x));
        chain(
            p,
            &[
                (at(ob.x, oa.y), String::new()),
                (at(ob.x, ia.y), mm(ia.y - oa.y)),
                (at(ob.x, ib.y), mm(ib.y - ia.y)),
                (at(ob.x, ob.y), mm(ob.y - ib.y)),
            ],
            -8.0,
        );
        p.dim(at(ob.x, oa.y), at(ob.x, ob.y), -15.0, mm(ob.y - oa.y));
        if let Some((a, b)) = s.opening {
            chain(
                p,
                &[
                    (at(ia.x, ob.y), String::new()),
                    (at(a.x, ob.y), mm(a.x - ia.x)),
                    (at(b.x, ob.y), mm(b.x - a.x)),
                    (at(ib.x, ob.y), mm(ib.x - b.x)),
                ],
                6.0,
            );
        }
        // the pipes from the front's inner face
        let mut row = vec![(at(oa.x, ia.y), String::new())];
        let mut last = ia.y;
        let mut ys: Vec<f64> = s.axes.iter().map(|a| a.0).collect();
        ys.sort_by(f64::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        for y in ys {
            row.push((at(oa.x, y), mm(y - last)));
            last = y;
        }
        if row.len() > 1 {
            chain(p, &row, 8.0 + 0.6 * k);
        }
    }
    at(x0, ylo).y - 26.0
}

/// The assembly's numbers in circles in a row over (or under) it, a
/// leader from each to its part; spread so none overlaps.
fn bubbles(
    p: &mut Pen2,
    s: &Shape,
    numbers: &[(String, usize, usize)],
    at: impl Fn(DVec2) -> DVec2,
    outline: impl Fn(&Part) -> Vec<DVec2>,
    over: bool,
) {
    if numbers.is_empty() {
        return;
    }
    // each part's top (or bottom) middle on paper
    let mut spots: Vec<DVec2> = numbers
        .iter()
        .map(|(_, i, _)| {
            let h: Vec<DVec2> = outline(&s.parts[*i]).into_iter().map(&at).collect();
            let x = h.iter().map(|q| q.x).sum::<f64>() / h.len().max(1) as f64;
            let y = if over {
                h.iter().map(|q| q.y).fold(f64::MIN, f64::max)
            } else {
                h.iter().map(|q| q.y).fold(f64::MAX, f64::min)
            };
            DVec2::new(x, y)
        })
        .collect();
    // the row's height: clear of every part by 12 mm
    let row_y = if over {
        spots.iter().map(|q| q.y).fold(f64::MIN, f64::max) + 14.0
    } else {
        spots.iter().map(|q| q.y).fold(f64::MAX, f64::min) - 14.0
    };
    // the numbers along the row, in order, 5.5 mm apart at least, the
    // row centred on the parts
    let r = 2.2;
    let gap = 2.0 * r + 1.0;
    let mut xs: Vec<f64> = spots.iter().map(|q| q.x).collect();
    let mut order: Vec<usize> = (0..xs.len()).collect();
    order.sort_by(|a, b| xs[*a].total_cmp(&xs[*b]));
    for w in 1..order.len() {
        let (a, b) = (order[w - 1], order[w]);
        if xs[b] < xs[a] + gap {
            xs[b] = xs[a] + gap;
        }
    }
    let want: f64 = spots.iter().map(|q| q.x).sum::<f64>() / spots.len() as f64;
    let have: f64 = xs.iter().sum::<f64>() / xs.len() as f64;
    for x in xs.iter_mut() {
        *x += want - have;
    }
    for (n, (spot, x)) in spots.iter_mut().zip(xs).enumerate() {
        let c = DVec2::new(x, row_y);
        let edge = if over { c.y - r } else { c.y + r };
        p.line(*spot, DVec2::new(c.x, edge), THIN);
        p.circle(c, r, THIN);
        p.text(
            c - DVec2::new(0.0, 1.0),
            &(n + 1).to_string(),
            2.2,
            Anchor::Middle,
        );
    }
}

/// The list of the numbered parts, the shaft's build-up and TP BVS's
/// conditions, from `y` down.
fn legend(p: &mut Pen2, s: &Shape, numbers: &[(String, usize, usize)], x: f64, y: f64) {
    let mut y = y;
    p.text(
        DVec2::new(x, y),
        &tr("Water meter assembly"),
        HEAD,
        Anchor::Start,
    );
    y -= 6.0;
    for (n, (name, _, count)) in numbers.iter().enumerate() {
        p.text(DVec2::new(x, y), &format!("{}", n + 1), TEXT, Anchor::Start);
        p.text(DVec2::new(x + 8.0, y), &tr(name), TEXT, Anchor::Start);
        p.text(
            DVec2::new(x + 130.0, y),
            &format!("{count} {}", tr("pcs")),
            TEXT,
            Anchor::Start,
        );
        y -= 4.0;
    }
    y -= 3.0;
    p.text(DVec2::new(x, y), &tr("Shaft"), HEAD, Anchor::Start);
    y -= 6.0;
    let mut rows: Vec<String> = vec![];
    if !s.inside_text().is_empty() {
        rows.push(format!("{}: {}", tr("Inside size"), s.inside_text()));
    }
    // each layer and the concrete, its thickness, as modelled
    let thick = |name: &str| {
        s.parts
            .iter()
            .find(|q| q.name == name)
            .map(|q| q.hi.z - q.lo.z)
    };
    let mut shell = vec![];
    if let (Some((oa, _)), Some((ia, _))) = (s.outer, s.inner) {
        shell.push(format!("{} {}", tr("walls"), mm(ia.x - oa.x)));
    }
    if let Some(f) = thick("Shaft floor") {
        shell.push(format!("{} {}", tr("floor"), mm(f)));
    }
    if let Some((a, b)) = s.roof {
        shell.push(format!("{} {}", tr("roof slab"), mm(b - a)));
    }
    if !shell.is_empty() {
        rows.push(format!(
            "{}: {}",
            tr("Watertight concrete C30/37"),
            shell.join(", ")
        ));
    }
    let bed: Vec<String> = ["Sand bed", "Lean concrete", "Gravel"]
        .iter()
        .filter_map(|n| thick(n).map(|t| format!("{} {}", tr(n).to_lowercase(), mm(t))))
        .collect();
    if !bed.is_empty() {
        rows.push(format!("{}: {}", tr("Laid on"), bed.join(", ")));
    }
    let steps = s.parts.iter().filter(|q| q.role == Role::Step).count();
    if steps > 0 {
        // a step is three bars (its tread and two arms)
        let n = s
            .parts
            .iter()
            .filter(|q| q.role == Role::Step)
            .map(|q| (q.lo.z * 1000.0).round() as i64)
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        rows.push(format!(
            "{}: {n} {}",
            tr("Steps, plastic-coated steel"),
            tr("pcs")
        ));
    }
    if let Some((a, b)) = s.opening {
        rows.push(format!(
            "{} {} × {}",
            tr("Entry opening with a cast-iron cover"),
            mm(b.x - a.x),
            mm(b.y - a.y)
        ));
    }
    for r in rows {
        p.text(DVec2::new(x, y), &format!("– {r}"), TEXT, Anchor::Start);
        y -= 4.0;
    }
    y -= 3.0;
    p.text(
        DVec2::new(x, y),
        &tr("Conditions of TP BVS 07/2025"),
        HEAD,
        Anchor::Start,
    );
    y -= 6.0;
    for note in [
        "VI.3a: at most 10 m from the public main and at most 1 m behind the plot's boundary",
        "VI.3f: watertight, drained (not into the sewer connection) and ventilated; no surface water gets in",
        "VI.3g: fixed steps with an anti-slip finish, 250 to 330 between their axes",
        "VI.3n, o, q: entry opening at least 600 × 600, its frame fixed in the roof slab; unpaved ground paved 0,25 m round the cover",
        "VI.3v: inside at least 900 × 1200 × 1500 for DN 25 to DN 50 (one meter); the entry riser is not counted in the height",
        "VI.5c: the meter at least 100 above the floor and at least 600 under the roof (frost)",
        "Príloha č. 2: the service pipe 130 to 150 from the shaft's wall, sealed where it passes the wall",
    ] {
        p.text(
            DVec2::new(x, y),
            &format!("– {}", tr(note)),
            TEXT,
            Anchor::Start,
        );
        y -= 4.0;
    }
}

/// The shaft's drawing scale kept at [`SCALE`]: nothing to change.
pub fn keep_scale(_model: &Model) -> Option<Transaction> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::catalogue::site::{water_meter_shaft, water_meter_shaft_two};

    fn texts(d: &PlanView) -> Vec<String> {
        d.items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } | PlanItem::Dimension { text, .. } => {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect()
    }

    fn placed_doc(two: bool) -> (creabim_core::Document, ElementId) {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let c = if two {
            water_meter_shaft_two()
        } else {
            water_meter_shaft()
        };
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &c, level, DVec2::new(-10.0, -5.0), 0.0);
        doc.commit(tx).unwrap();
        (doc, id)
    }

    #[test]
    fn the_shaft_is_drawn_with_its_sizes_and_assembly() {
        let (mut doc, id) = placed_doc(false);
        assert_eq!(shafts(doc.model()), vec![id]);
        let view = new_view(doc.model(), id).unwrap();
        let vid = view.id;
        doc.commit(Transaction::new("v").insert(view)).unwrap();
        let d = drawing(vid, doc.model());
        let all = texts(&d);
        let has = |s: &str| all.iter().any(|x| x == s);
        // inside 1200 × 900 × 1800, walls 100, floor 150, roof 120 (ZTI.006)
        for s in ["1200", "900", "1800", "100", "150", "120", "1400", "1100"] {
            assert!(has(s), "{s} {all:?}");
        }
        // the meter 400 over the floor, the pipe 150 off the front
        assert!(has("400"), "{all:?}");
        assert!(
            all.iter().any(|x| x.contains("1200 × 900 × 1800")),
            "{all:?}"
        );
        // every numbered part listed: the meter and the strainer among them
        assert!(
            all.iter().any(|x| x.contains("Water meter DN 20")),
            "{all:?}"
        );
        assert!(all.iter().any(|x| x.contains("HERZ 2662")), "{all:?}");
        // its levels from ±0,000
        assert!(all.iter().any(|x| x.starts_with('±') || x.starts_with('-')));
        let (lo, hi) = d.bounds().unwrap();
        assert!(hi.y <= 6.0 && lo.x >= -1.0, "{lo} {hi}");
    }

    #[test]
    fn two_meters_are_counted_twice() {
        let (mut doc, id) = placed_doc(true);
        let view = new_view(doc.model(), id).unwrap();
        let vid = view.id;
        doc.commit(Transaction::new("v").insert(view)).unwrap();
        let e = doc.model().get(id).unwrap();
        let t = creabim_core::objects::type_of(doc.model(), e).unwrap();
        let s = Shape::of(doc.model(), t);
        assert_eq!(s.axes.len(), 2);
        let meter = s
            .positions()
            .into_iter()
            .find(|p| p.0.starts_with("Water meter DN"))
            .unwrap();
        assert_eq!(meter.2, 2);
        assert!(!texts(&drawing(vid, doc.model())).is_empty());
    }

    #[test]
    fn its_sheet_is_made_once() {
        let (mut doc, id) = placed_doc(false);
        let (tx, sheet) = crate::docset::shaft_sheet(doc.model(), id).unwrap();
        doc.commit(tx.unwrap()).unwrap();
        let Some(ElementKind::Sheet(s)) = doc.model().get(sheet).map(|e| &e.kind) else {
            panic!()
        };
        assert!(s.number.ends_with("_VS"), "{}", s.number);
        let (tx, again) = crate::docset::shaft_sheet(doc.model(), id).unwrap();
        assert_eq!(again, sheet);
        assert!(tx.is_none());
        assert_eq!(views_of(doc.model(), id).len(), 1);
    }
}
