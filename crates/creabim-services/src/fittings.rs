//! The fittings pipes need where they meet, found from how they are
//! drawn and never stored (PilonDesigner's `fittings.ts`,
//! `pipebends.ts`): two pipes make an elbow (a change of direction), a
//! reducer (of size) or a transition (of material); three a tee (a
//! branch, in drainage); four a cross. Where the pipe type comes with its
//! maker's fittings, the fitting is that maker's, by name and code. A
//! pipe that is bent rather than fitted takes no elbow.

use crate::pipe_types::{self, Fitting as CatalogueFitting, Medium, PipeType};
pub use creabim_core::mep::FittingKind;
use creabim_core::mep::{OwnFitting, Pipe, SystemKind};
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec3;
use std::collections::BTreeMap;

/// A fitting where pipes meet.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitting {
    pub kind: FittingKind,
    /// Where, in the model, m.
    pub pos: DVec3,
    pub level: ElementId,
    pub system: String,
    pub pipe_type: String,
    /// Outside diameters of the pipes it joins, mm, largest first.
    pub d: Vec<f64>,
    /// An elbow's or a branch's angle, degrees.
    pub angle: Option<f64>,
    pub pipes: Vec<ElementId>,
    /// What a schedule calls it.
    pub label: String,
    /// Its maker's code, if it is a maker's.
    pub code: String,
}

/// A node's key: its place to the millimetre.
pub fn key(p: DVec3) -> [i64; 3] {
    [p.x, p.y, p.z].map(|v| (v * 1000.0).round() as i64)
}

/// A pipe's ends in the model (its level's height added).
pub fn ends(model: &Model, p: &Pipe) -> (DVec3, DVec3) {
    let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
    (p.start + z, p.end + z)
}

/// The bending radius of a pipe that is bent rather than fitted, m: its
/// type allows it up to a size, at so many diameters with a bender.
pub fn bend_radius(p: &Pipe) -> Option<f64> {
    if p.height_mm.is_some() {
        return None;
    }
    let b = pipe_types::by_id(&p.pipe_type)?.bend?;
    (p.outer_mm <= b.max_outer_mm + 1e-6).then_some(p.outer_mm * b.r_tool / 1000.0)
}

/// The radius two pipes meeting at an angle are bent at instead of taking
/// an elbow: the same bendable pipe both sides, turning by 5° to 175°,
/// with arms `la` and `lb` long enough for the arc. `th` is the angle
/// between the arms, radians.
pub fn bend(p: &Pipe, q: &Pipe, la: f64, lb: f64, th: f64) -> Option<f64> {
    let least = 5.0_f64.to_radians();
    if th < least || std::f64::consts::PI - th < least {
        return None;
    }
    let same = q.pipe_type == p.pipe_type
        && q.system == p.system
        && (q.outer_mm - p.outer_mm).abs() < 1e-6;
    let r = bend_radius(p).filter(|_| same)?;
    // an arc too long for short arms is a fitting
    (r / (th / 2.0).tan() <= 0.45 * la.min(lb)).then_some(r)
}

/// One pipe's end at a node.
struct End<'a> {
    id: ElementId,
    pipe: &'a Pipe,
    /// Unit vector from the node along the pipe, and the pipe's length.
    dir: DVec3,
    len: f64,
}

/// The model's pipes' ends by node, in a fixed order.
fn nodes(model: &Model) -> BTreeMap<[i64; 3], (DVec3, Vec<End<'_>>)> {
    let mut at: BTreeMap<[i64; 3], (DVec3, Vec<End>)> = BTreeMap::new();
    let mut pipes: Vec<(ElementId, &Pipe)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            // the underfloor heating's are in its own bill
            ElementKind::Pipe(p) if !creabim_core::mep::is_ufh(e) => Some((e.id, p)),
            _ => None,
        })
        .collect();
    pipes.sort_by_key(|(id, _)| *id);
    let pipes_all = pipes.clone();
    for (id, pipe) in pipes {
        let (a, b) = ends(model, pipe);
        let len = a.distance(b);
        if len < 1e-6 {
            continue;
        }
        for (node, far) in [(a, b), (b, a)] {
            at.entry(key(node))
                .or_insert_with(|| (node, vec![]))
                .1
                .push(End {
                    id,
                    pipe,
                    dir: (far - node) / len,
                    len,
                });
        }
    }
    // a pipe running on through a node, not split there (a branch joined
    // to its middle): both its arms meet the branch
    for (id, pipe) in &pipes_all {
        let (a, b) = ends(model, pipe);
        let len = a.distance(b);
        if len < 0.02 {
            continue;
        }
        let dir = (b - a) / len;
        for (node, list) in at.values_mut() {
            if list.iter().any(|x| x.id == *id) {
                continue;
            }
            let s = (*node - a).dot(dir);
            if s < 0.01 || s > len - 0.01 || (a + dir * s).distance(*node) > 0.003 {
                continue;
            }
            for (d, l) in [(dir, len - s), (-dir, s)] {
                list.push(End {
                    id: *id,
                    pipe,
                    dir: d,
                    len: l,
                });
            }
        }
    }
    at
}

/// A number as Slovak schedules write it: a comma, no trailing zero.
fn sk(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.1}").replace('.', ",")
    }
}

/// The maker's fitting of `kind` for these sizes (and the nearest angle).
fn item<'a>(
    t: Option<&'a PipeType>,
    kind: &str,
    d1: f64,
    d2: Option<f64>,
    angle: Option<f64>,
) -> Option<&'a CatalogueFitting> {
    let mut items = t?.fittings.iter().filter(|f| {
        f.kind == kind
            && (f.d1 - d1).abs() < 0.6
            && d2.is_none_or(|d2| (f.d2.unwrap_or(f.d1) - d2).abs() < 0.6)
    });
    let first = items.next()?;
    let Some(angle) = angle else {
        return Some(first);
    };
    let off = |f: &CatalogueFitting| (f.angle.unwrap_or(90.0) - angle).abs();
    Some(items.fold(first, |b, f| if off(f) < off(b) { f } else { b }))
}

const STD_ANGLES: [f64; 5] = [90.0, 87.0, 45.0, 30.0, 15.0];

/// The fittings of the whole model.
pub fn derive(model: &Model) -> Vec<Fitting> {
    let mut out = vec![];
    let free = free_ends(model);
    for (pos, list) in nodes(model).into_values() {
        if let [x] = list.as_slice() {
            // a drain's free upper end: a plug (George 2026-12-09)
            if is_plugged(&free, pos, x) {
                let p = crate::drainacc::plug(x.pipe);
                out.push(Fitting {
                    kind: FittingKind::Plug,
                    pos,
                    level: x.pipe.level,
                    system: x.pipe.system.clone(),
                    pipe_type: x.pipe.pipe_type.clone(),
                    d: vec![x.pipe.outer_mm],
                    angle: None,
                    pipes: vec![x.id],
                    label: p.label,
                    code: p.code,
                });
            } else if is_drain(x.pipe.kind()) {
                // a fixture's or a funnel's outlet into the pipe
                if let Some(d) = outlet_at(model, &free, pos, x.pipe.outer_mm) {
                    let t = pipe_types::by_id(&x.pipe.pipe_type);
                    for p in outlet_parts(t, x.pipe.outer_mm, d, 0) {
                        out.push(Fitting {
                            kind: p.kind,
                            pos,
                            level: x.pipe.level,
                            system: x.pipe.system.clone(),
                            pipe_type: x.pipe.pipe_type.clone(),
                            d: p.d,
                            angle: None,
                            pipes: vec![x.id],
                            label: p.label,
                            code: p.code,
                        });
                    }
                }
            }
            continue;
        }
        if list.len() < 2 {
            continue;
        }
        // chosen by hand
        if let Some((x, parts)) = own_parts(model, pos, &list) {
            for f in parts {
                out.push(Fitting {
                    kind: f.kind,
                    pos,
                    level: x.pipe.level,
                    system: x.pipe.system.clone(),
                    pipe_type: x.pipe.pipe_type.clone(),
                    d: f.d.clone(),
                    angle: f.angle,
                    pipes: list.iter().map(|x| x.id).collect(),
                    label: f.label.clone(),
                    code: f.code.clone(),
                });
            }
            continue;
        }
        // the largest pipe names the fitting
        let main = list
            .iter()
            .fold(&list[0], |b, x| {
                if x.pipe.outer_mm > b.pipe.outer_mm {
                    x
                } else {
                    b
                }
            })
            .pipe;
        let mut d: Vec<f64> = list.iter().map(|x| x.pipe.outer_mm).collect();
        d.sort_by(|a, b| b.total_cmp(a));
        let t = pipe_types::by_id(&main.pipe_type);
        let material = t.map_or("", |t| t.material.as_str());
        let drain = t.is_some_and(|t| t.media.contains(&Medium::Kanal));
        let size = |p: &Pipe| {
            pipe_types::by_id(&p.pipe_type).map_or_else(
                || sk(p.nominal_mm),
                |t| t.size_label(p.nominal_mm, p.height_mm),
            )
        };
        // a duct's sizes as its drawings write them (Ø125, 400/200), not
        // its outside
        let duct = t.is_some_and(|t| t.shape.is_some());
        let szn = |v: f64| -> String {
            match list.iter().find(|x| (x.pipe.outer_mm - v).abs() < 0.1) {
                Some(x) if duct => size(x.pipe),
                _ => sk(v),
            }
        };
        // flexible hoses bend where they turn and meet only in the
        // boxes at their ends (George 2026-12-16: no elbows or crosses
        // in the bill of a radial hose system)
        let flex = |p: &Pipe| pipe_types::by_id(&p.pipe_type).is_some_and(|t| t.flex);
        if list.iter().all(|x| flex(x.pipe)) {
            continue;
        }
        let mut push = |kind, angle: Option<f64>, label: String, code: Option<&str>| {
            out.push(Fitting {
                kind,
                pos,
                level: main.level,
                system: main.system.clone(),
                pipe_type: main.pipe_type.clone(),
                d: d.clone(),
                angle,
                pipes: list.iter().map(|x| x.id).collect(),
                label: label.replace("  ", " ").trim().to_string(),
                code: code.unwrap_or_default().to_string(),
            })
        };
        // a drain: the maker's pieces it is put together from (George
        // 2026-12-09), as the plan marks them
        if drain_node(&list) {
            for p in drain_parts(&list, out_arm(&list)) {
                out.push(Fitting {
                    kind: p.kind,
                    pos,
                    level: main.level,
                    system: main.system.clone(),
                    pipe_type: main.pipe_type.clone(),
                    d: p.d,
                    angle: p.angle,
                    pipes: list.iter().map(|x| x.id).collect(),
                    label: p.label.replace("  ", " ").trim().to_string(),
                    code: p.code,
                });
            }
            continue;
        }
        match list.as_slice() {
            [x, y] => {
                let th = x.dir.dot(y.dir).clamp(-1.0, 1.0).acos();
                // how far the run turns from straight on
                let dev = 180.0 - th.to_degrees();
                if x.pipe.pipe_type != y.pipe.pipe_type {
                    let (tx, ty) = (
                        pipe_types::by_id(&x.pipe.pipe_type),
                        pipe_types::by_id(&y.pipe.pipe_type),
                    );
                    fn m(t: Option<&PipeType>) -> &str {
                        t.map_or("", |t| t.material.as_str())
                    }
                    let (o1, o2) = (x.pipe.outer_mm, y.pipe.outer_mm);
                    // a maker's adaptor: PE to copper by both sizes, PE to steel by the PE's
                    let it = (m(ty).contains("Meď"))
                        .then(|| item(tx, "PeCu", o1, Some(o2), None))
                        .flatten()
                        .or_else(|| {
                            m(tx)
                                .contains("Meď")
                                .then(|| item(ty, "PeCu", o2, Some(o1), None))
                                .flatten()
                        })
                        .or_else(|| {
                            m(ty)
                                .contains("Oceľ")
                                .then(|| item(tx, "PeSteelBend", o1, None, None))
                                .flatten()
                        })
                        .or_else(|| {
                            m(tx)
                                .contains("Oceľ")
                                .then(|| item(ty, "PeSteelBend", o2, None, None))
                                .flatten()
                        });
                    // PE in the ground to multilayer in the house: a
                    // compression adaptor with a female thread on the PE
                    // and the maker's press adaptor with the same male
                    // thread on the multilayer pipe
                    let pe_ml = |a: Option<&'static PipeType>,
                                 oa: f64,
                                 b: Option<&'static PipeType>,
                                 ob: f64| {
                        let f = item(a, "PeThreadF", oa, None, None)?;
                        let th = f.thread.as_deref()?;
                        let mut ms = b?
                            .fittings
                            .iter()
                            .filter(|g| g.kind == "PressMale" && g.thread.as_deref() == Some(th));
                        // the press end the pipe's size, else the nearest
                        let first = ms.next()?;
                        let g = ms.fold(first, |x, y| {
                            if (y.d1 - ob).abs() < (x.d1 - ob).abs() {
                                y
                            } else {
                                x
                            }
                        });
                        Some((f, g))
                    };
                    let two = pe_ml(tx, o1, ty, o2).or_else(|| pe_ml(ty, o2, tx, o1));
                    if let Some((f, g)) = two {
                        let label = format!(
                            "{} d{}×Rp {} + {} {}×R {}",
                            f.name,
                            sk(f.d1),
                            f.thread.as_deref().unwrap_or(""),
                            g.name,
                            sk(g.d1),
                            g.thread.as_deref().unwrap_or("")
                        );
                        let code = format!("{} + {}", f.code, g.code);
                        push(
                            FittingKind::Transition,
                            (dev > 5.0).then_some(dev.round()),
                            label,
                            Some(code.as_str()),
                        );
                        continue;
                    }
                    let label = match it {
                        Some(it) => format!(
                            "{} d{}{}",
                            it.name,
                            sk(it.d1),
                            match (&it.thread, it.d2) {
                                (Some(t), _) => format!("×{t}"),
                                (None, Some(d2)) => format!("×{}", sk(d2)),
                                _ => String::new(),
                            }
                        ),
                        None => format!(
                            "Prechod {} {} / {} {}",
                            m(tx),
                            size(x.pipe),
                            m(ty),
                            size(y.pipe)
                        ),
                    };
                    push(
                        FittingKind::Transition,
                        (dev > 5.0).then_some(dev.round()),
                        label,
                        it.map(|i| i.code.as_str()),
                    );
                } else if (x.pipe.outer_mm - y.pipe.outer_mm).abs() > 0.1 {
                    let it = item(t, "Reducer", d[0], Some(d[1]), None);
                    let label = match it {
                        Some(it) => format!("{} d{}/{}", it.name, sk(d[0]), sk(d[1])),
                        None => format!("Redukcia {material} {}/{}", szn(d[0]), szn(d[1])),
                    };
                    push(
                        FittingKind::Reducer,
                        None,
                        label,
                        it.map(|i| i.code.as_str()),
                    );
                    // a drain that turns where it changes size: a reducer
                    // in the larger pipe's socket and an elbow of the
                    // smaller size (drainage makes no reducing elbow)
                    if drain && dev > 5.0 {
                        let angle = STD_ANGLES
                            .iter()
                            .copied()
                            .find(|a| (a - dev).abs() < 3.0)
                            .unwrap_or(dev.round());
                        let angle = if angle == 90.0 { 87.0 } else { angle };
                        let small = if x.pipe.outer_mm < y.pipe.outer_mm {
                            x.pipe
                        } else {
                            y.pipe
                        };
                        let it = item(t, "Elbow", d[1], None, Some(angle));
                        let label = match it {
                            Some(it) => format!("{} d{}", it.name, sk(d[1])),
                            None => format!("Koleno {}° {material} {}", sk(angle), size(small)),
                        };
                        push(
                            FittingKind::Elbow,
                            Some(angle),
                            label,
                            it.map(|i| i.code.as_str()),
                        );
                    }
                } else if dev > 5.0 && bend(x.pipe, y.pipe, x.len, y.len, th).is_none() {
                    let angle = STD_ANGLES
                        .iter()
                        .copied()
                        .find(|a| (a - dev).abs() < 3.0)
                        .unwrap_or(dev.round());
                    // drainage has no square elbow
                    let angle = if drain && angle == 90.0 { 87.0 } else { angle };
                    let it = item(t, "Elbow", d[0], None, Some(angle));
                    let label = match it {
                        Some(it) => format!("{} d{}", it.name, sk(d[0])),
                        None => format!("Koleno {}° {material} {}", sk(angle), size(main)),
                    };
                    push(
                        FittingKind::Elbow,
                        Some(angle),
                        label,
                        it.map(|i| i.code.as_str()),
                    );
                }
                // straight on in the same pipe: none (couplings by bar
                // length are not counted)
            }
            [_, _, _] => {
                // the branch is the pipe off the straightest pair; its
                // angle is to the nearer way of the run
                let c = |i: usize, j: usize| list[i].dir.dot(list[j].dir);
                let (ri, rj, bi) = run_of(&list);
                // the run going on smaller through the tee: a reducer
                // behind it, as the drawing marks it
                let (o1, o2) = (list[ri].pipe.outer_mm, list[rj].pipe.outer_mm);
                if (o1 - o2).abs() > 0.1
                    && list[ri].pipe.pipe_type == list[rj].pipe.pipe_type
                    && list[ri].pipe.system == list[rj].pipe.system
                {
                    let (big, small) = (o1.max(o2), o1.min(o2));
                    let it = item(t, "Reducer", big, Some(small), None);
                    let label = match it {
                        Some(it) => format!("{} d{}/{}", it.name, sk(big), sk(small)),
                        None => format!("Redukcia {material} {}/{}", szn(big), szn(small)),
                    };
                    push(
                        FittingKind::Reducer,
                        None,
                        label,
                        it.map(|i| i.code.as_str()),
                    );
                }
                let br = [ri, rj]
                    .into_iter()
                    .map(|r| c(bi, r).clamp(-1.0, 1.0).acos().to_degrees())
                    .fold(f64::MAX, f64::min);
                let od = if br < 60.0 { 45.0 } else { 87.0 };
                // a drain's branch by its angle too: 45° or square
                let at = drain.then_some(od);
                let it = item(t, "Tee", d[0], Some(d[2]), at)
                    .or_else(|| item(t, "Tee", d[0], Some(d[0]), at));
                let kind = if drain {
                    FittingKind::Branch
                } else {
                    FittingKind::Tee
                };
                let label = match it {
                    Some(it) => format!(
                        "{} d{}{}",
                        it.name,
                        sk(it.d1),
                        match it.d2 {
                            Some(d2) if (d2 - it.d1).abs() > 0.1 => format!("/{}", sk(d2)),
                            _ => String::new(),
                        }
                    ),
                    None => format!(
                        "{} {material} {}",
                        if drain {
                            format!("Odbočka {}°", sk(od))
                        } else {
                            "T-kus".to_string()
                        },
                        if d[2] < d[0] - 0.1 {
                            format!("{}/{}", szn(d[0]), szn(d[2]))
                        } else {
                            szn(d[0])
                        }
                    ),
                };
                push(
                    kind,
                    drain.then_some(od),
                    label,
                    it.map(|i| i.code.as_str()),
                );
            }
            _ => push(
                FittingKind::Cross,
                None,
                format!("Kríž {material} {}", szn(d[0])),
                None,
            ),
        }
    }
    out
}

/// The fittings chosen by hand where the pipes of `list` meet at `pos`,
/// and the pipe they are kept with.
fn own_parts<'a, 'b>(
    model: &Model,
    pos: DVec3,
    list: &'b [End<'a>],
) -> Option<(&'b End<'a>, &'a [OwnFitting])> {
    list.iter().find_map(|x| {
        let fits = x.pipe.fits.iter().find(|f| {
            let (a, b) = ends(model, x.pipe);
            key(if f.end { b } else { a }) == key(pos)
        })?;
        Some((x, fits.parts.as_slice()))
    })
}

/// Fittings chosen by hand as a drain's plan marks them, each on the arm
/// the program would put its kind (`auto`), else on the smaller pipe.
fn own_drain_parts(
    list: &[End],
    out: usize,
    own: &[OwnFitting],
    auto: &[DrainPart],
) -> Vec<DrainPart> {
    let small = (0..list.len())
        .filter(|i| *i != out)
        .min_by(|a, b| list[*a].pipe.outer_mm.total_cmp(&list[*b].pipe.outer_mm));
    own.iter()
        .map(|f| {
            let (d1, d2) = (f.d.first().copied(), f.d.get(1).copied());
            let mark = match (f.kind, d1, d2, f.angle) {
                (FittingKind::Reducer, Some(a), Some(b), _) => format!("R{}/{}", sk(b), sk(a)),
                (FittingKind::Branch | FittingKind::Tee, Some(a), b, _) => {
                    format!("O{}/{}", sk(a), sk(b.unwrap_or(a)))
                }
                (FittingKind::Elbow, _, _, Some(a)) => format!("{}°", sk(a)),
                _ => String::new(),
            };
            DrainPart {
                kind: f.kind,
                arm: match f.kind {
                    FittingKind::Branch | FittingKind::Tee | FittingKind::Cross => None,
                    k => auto.iter().find(|p| p.kind == k).map_or(small, |p| p.arm),
                },
                mark,
                label: f.label.clone(),
                code: f.code.clone(),
                d: f.d.clone(),
                angle: f.angle,
            }
        })
        .collect()
}

/// The fittings at an end of pipe `id`, chosen by hand or found.
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    pub parts: Vec<OwnFitting>,
    /// Chosen by hand: the pipe they are kept with, and which end of it.
    pub own: Option<(ElementId, bool)>,
}

/// What is at the start (`end` false) or end of pipe `id`; none where no
/// pipe meets it.
pub fn joint(model: &Model, id: ElementId, end: bool) -> Option<Joint> {
    let ElementKind::Pipe(p) = &model.get(id)?.kind else {
        return None;
    };
    let (a, b) = ends(model, p);
    let at = key(if end { b } else { a });
    let nodes = nodes(model);
    let (pos, list) = nodes.get(&at).filter(|n| n.1.len() > 1)?;
    if let Some((x, parts)) = own_parts(model, *pos, list) {
        let (a, _) = ends(model, x.pipe);
        return Some(Joint {
            parts: parts.to_vec(),
            own: Some((x.id, key(a) != at)),
        });
    }
    let parts = derive(model)
        .into_iter()
        .filter(|f| key(f.pos) == at)
        .map(|f| OwnFitting {
            kind: f.kind,
            label: f.label,
            code: f.code,
            d: f.d,
            angle: f.angle,
        })
        .collect();
    Some(Joint { parts, own: None })
}

/// The fittings the makers of the pipes meeting at an end of pipe `id`
/// have for their sizes, to choose from.
pub fn choices(model: &Model, id: ElementId, end: bool) -> Vec<OwnFitting> {
    let Some(ElementKind::Pipe(p)) = model.get(id).map(|e| &e.kind) else {
        return vec![];
    };
    let (a, b) = ends(model, p);
    let nodes = nodes(model);
    let Some((_, list)) = nodes.get(&key(if end { b } else { a })) else {
        return vec![];
    };
    let sizes: Vec<f64> = list.iter().map(|x| x.pipe.outer_mm).collect();
    let fits = |d: f64| sizes.iter().any(|s| (s - d).abs() < 0.6);
    let mut types: Vec<&PipeType> = vec![];
    for x in list {
        if let Some(t) = pipe_types::by_id(&x.pipe.pipe_type) {
            if types.iter().all(|u| u.id != t.id) {
                types.push(t);
            }
        }
    }
    let mut out: Vec<OwnFitting> = vec![];
    for f in types.iter().flat_map(|t| &t.fittings) {
        if !fits(f.d1) && !f.d2.is_some_and(fits) {
            continue;
        }
        let kind = match f.kind.as_str() {
            "Elbow" => FittingKind::Elbow,
            "Tee" if list.iter().any(|x| is_drain(x.pipe.kind())) => FittingKind::Branch,
            "Tee" => FittingKind::Tee,
            "Reducer" => FittingKind::Reducer,
            _ => FittingKind::Transition,
        };
        let mut size = sk(f.d1);
        if let Some(d2) = f.d2.filter(|d| (d - f.d1).abs() > 0.1) {
            size += &format!("/{}", sk(d2));
        }
        if let Some(t) = &f.thread {
            size += &format!("×{t}");
        }
        let one = OwnFitting {
            kind,
            label: format!("{} d{size}", f.name),
            code: f.code.clone(),
            d: std::iter::once(f.d1).chain(f.d2).collect(),
            angle: f.angle,
        };
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

/// A line of the fittings schedule: so many of one fitting in a system.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub system: String,
    pub kind: FittingKind,
    pub label: String,
    pub code: String,
    pub count: usize,
}

/// The fittings counted for a schedule: by system, then by name.
pub fn summary(fittings: &[Fitting]) -> Vec<Line> {
    let mut m: BTreeMap<(String, String), Line> = BTreeMap::new();
    for f in fittings {
        m.entry((f.system.clone(), f.label.clone()))
            .or_insert_with(|| Line {
                system: f.system.clone(),
                kind: f.kind,
                label: f.label.clone(),
                code: f.code.clone(),
                count: 0,
            })
            .count += 1;
    }
    m.into_values().collect()
}

/// A line of the insulation schedule: one thickness on one size of pipe
/// in one system (PilonDesigner's `pipeSchedule` insul rows).
#[derive(Clone, Debug, PartialEq)]
pub struct InsulationLine {
    pub system: String,
    /// The pipe's outside diameter (the insulation's inside), mm.
    pub outer_mm: f64,
    pub mm: f64,
    /// Heat insulation, else against condensation.
    pub heat: bool,
    /// Metres of pipe it goes on.
    pub length: f64,
    /// With `waste_pct` more for offcuts.
    pub gross: f64,
    pub pipes: Vec<ElementId>,
}

/// The insulation the pipes drawn need, by system, size and thickness:
/// what was typed on each, else what its system wants
/// ([`Pipe::insulation`]); `waste_pct` is added for offcuts.
pub fn insulation(model: &Model, waste_pct: f64) -> Vec<InsulationLine> {
    let mut m: BTreeMap<(String, i64, i64), InsulationLine> = BTreeMap::new();
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        let mm = p.insulation();
        if mm <= 0.0 || p.height_mm.is_some() {
            continue;
        }
        let heat = creabim_core::mep::insulation_purpose(p.kind()) == "heat";
        let l = m
            .entry((
                p.system.clone(),
                (p.outer_mm * 10.0).round() as i64,
                (mm * 10.0).round() as i64,
            ))
            .or_insert_with(|| InsulationLine {
                system: p.system.clone(),
                outer_mm: p.outer_mm,
                mm,
                heat,
                length: 0.0,
                gross: 0.0,
                pipes: vec![],
            });
        l.length += p.length();
        l.pipes.push(e.id);
    }
    let mut out: Vec<InsulationLine> = m.into_values().collect();
    for l in &mut out {
        l.gross = l.length * (1.0 + waste_pct / 100.0);
    }
    out
}

/// A smaller pipe joined to a larger one at a node: it narrows there (a
/// reducer, a reducing tee or cross).
#[derive(Clone, Debug, PartialEq)]
pub struct Reduction {
    pub pos: DVec3,
    /// Unit vector from the node into the smaller pipe.
    pub dir: DVec3,
    pub pipe: ElementId,
    /// Outside diameters of the larger and of the smaller pipe, mm.
    pub d_big: f64,
    pub d_small: f64,
    /// The length of the pipe it is marked on, m.
    pub len: f64,
    /// At a tee or a branch (three pipes or more): the mark goes after
    /// it, a little way along the smaller pipe (George 2026-12-02).
    pub tee: bool,
    /// Unit vector from the node into the widest pipe there, and that
    /// pipe's length, m: where a plan marks it when the smaller pipe
    /// rises or drops there (seen end on).
    pub big_dir: DVec3,
    pub big_len: f64,
}

/// The reductions at a pipe's ends (start, end): the largest pipe of its
/// system there, mm, where this one is smaller. A drawing shows each as
/// a solid triangle pointing into the smaller pipe (STN EN ISO 6412).
pub fn reductions_of(model: &Model, p: &Pipe) -> [Option<f64>; 2] {
    let (a, b) = ends(model, p);
    let keys = [key(a), key(b)];
    let mut big = [p.outer_mm; 2];
    let mut other_type = [false; 2];
    let mut count = [0usize; 2];
    for e in model.iter() {
        let ElementKind::Pipe(q) = &e.kind else {
            continue;
        };
        let (qa, qb) = ends(model, q);
        let (ka, kb) = (key(qa), key(qb));
        if (ka == keys[0] && kb == keys[1]) || (ka == keys[1] && kb == keys[0]) {
            continue;
        }
        for i in 0..2 {
            if ka == keys[i] || kb == keys[i] {
                count[i] += 1;
                other_type[i] |= q.pipe_type != p.pipe_type && !drain_mates(p, q);
                if q.system == p.system {
                    big[i] = big[i].max(q.outer_mm);
                }
            }
        }
    }
    [0, 1].map(|i| {
        // two pipes of different makes: a transition, with its own mark
        // (drains of different makes are one socket into the other)
        let transition = count[i] == 1 && other_type[i];
        (big[i] > p.outer_mm + 0.1 && !transition).then_some(big[i])
    })
}

/// Does a drawing mark where this system's pipes change size with a
/// solid triangle: water, gas and heating (George 2026-12-02), not
/// drains, ducts, flues or refrigerant.
pub fn marks_reducers(k: SystemKind) -> bool {
    use SystemKind as K;
    matches!(
        k,
        K::ColdWater
            | K::HotWater
            | K::Circulation
            | K::FireWater
            | K::Gas
            | K::MedGas
            | K::HeatingSupply
            | K::HeatingReturn
            | K::CoolingSupply
            | K::CoolingReturn
    )
}

/// Of a node's three pipe ends, the two running straightest on (the run)
/// and the third (the branch).
fn run_of(list: &[End]) -> (usize, usize, usize) {
    let c = |i: usize, j: usize| list[i].dir.dot(list[j].dir);
    let pairs = [(0, 1, 2), (0, 2, 1), (1, 2, 0)];
    pairs.into_iter().fold(
        pairs[0],
        |b, x| if c(x.0, x.1) < c(b.0, b.1) { x } else { b },
    )
}

/// Where a pipe goes on smaller: at every node of water, gas or heating
/// pipes, each pipe of its system narrower than the widest there — a
/// reducer, the run through a tee going on smaller, a smaller branch off
/// a tee, a larger pipe teed into a smaller run (George 2026-12-02: the
/// branch to the washing machine and the 32 teed into the 26 must be
/// marked too). A scheme draws each as a solid triangle on the line, its
/// base on the larger pipe and its point into the smaller (STN EN ISO
/// 6412).
pub fn run_reductions(model: &Model) -> Vec<Reduction> {
    reductions(model)
        .into_iter()
        .filter(|r| match model.get(r.pipe).map(|e| &e.kind) {
            Some(ElementKind::Pipe(p)) => marks_reducers(p.kind()),
            _ => false,
        })
        .collect()
}

/// The reductions of the whole model.
pub fn reductions(model: &Model) -> Vec<Reduction> {
    let mut out = vec![];
    for (pos, list) in nodes(model).into_values() {
        if list.len() < 2 {
            continue;
        }
        if list.len() == 2
            && list[0].pipe.pipe_type != list[1].pipe.pipe_type
            && !drain_mates(list[0].pipe, list[1].pipe)
        {
            continue;
        }
        let big = list.iter().fold(&list[0], |b, x| {
            if x.pipe.outer_mm > b.pipe.outer_mm {
                x
            } else {
                b
            }
        });
        for x in &list {
            if x.pipe.outer_mm > big.pipe.outer_mm - 0.1 || x.pipe.system != big.pipe.system {
                continue;
            }
            out.push(Reduction {
                pos,
                dir: x.dir,
                pipe: x.id,
                d_big: big.pipe.outer_mm,
                d_small: x.pipe.outer_mm,
                len: x.len,
                tee: list.len() > 2,
                big_dir: big.dir,
                big_len: big.len,
            });
        }
    }
    out
}

/// Is it a drain the plans mark the fittings of (George 2026-12-09: foul
/// and rainwater alike)?
pub fn is_drain(k: SystemKind) -> bool {
    matches!(k, SystemKind::Sanitary | SystemKind::Storm)
}

/// A drain pipe's end at a fitting a plan marks (see [`drain_nodes`]).
#[derive(Clone, Debug, PartialEq)]
pub struct DrainArm {
    pub pipe: ElementId,
    /// Unit vector from the node along the pipe.
    pub dir: DVec3,
    /// The pipe's length that way, m.
    pub len: f64,
    /// Its outside diameter, mm.
    pub outer: f64,
    /// The water leaves the node this way (the arm falling most, else
    /// the widest).
    pub out: bool,
    /// Which of its pipe's fitting labels the node's is: 0 at its start,
    /// 1 at its end, more along it (a branch joined to its middle).
    pub n: u32,
}

/// One piece a drain's node is put together from, out of its maker's
/// catalogue where the pipe type has one (George 2026-12-09: "tvarovky
/// musia byť reálne ... treba to správne skladať").
#[derive(Clone, Debug, PartialEq)]
pub struct DrainPart {
    pub kind: FittingKind,
    /// The node's arm it sits in (a reducer's smaller end, an elbow's
    /// pipe); none for the branch itself.
    pub arm: Option<usize>,
    /// What the plan writes at it: "R125/160", "O160/125", "45°".
    pub mark: String,
    /// What a schedule calls it, and its maker's code.
    pub label: String,
    pub code: String,
    /// Its sizes, mm, largest first.
    pub d: Vec<f64>,
    pub angle: Option<f64>,
}

/// A node of foul or rainwater drains and the pieces it is put together
/// from, as the office's plans mark and write them (George 2026-12-09,
/// his sample drawings): reducers "R125/160" from the smaller to the
/// larger, the way the water goes; a branch "O160/125", the run, then
/// the branch; an elbow by its angle "45°".
#[derive(Clone, Debug, PartialEq)]
pub struct DrainNode {
    pub pos: DVec3,
    pub arms: Vec<DrainArm>,
    pub parts: Vec<DrainPart>,
    /// Of three pipes, the branch's arm.
    pub branch: Option<usize>,
}

impl DrainNode {
    /// The largest pipe there, mm.
    pub fn largest(&self) -> f64 {
        self.arms.iter().map(|a| a.outer).fold(0.0, f64::max)
    }
}

/// The arm the water leaves a node by: the one falling most, of two as
/// level the widest.
fn out_arm(list: &[End]) -> usize {
    let fall = |e: &End| e.dir.z * e.len;
    (1..list.len()).fold(0, |b, i| {
        let (x, y) = (&list[i], &list[b]);
        if fall(x) < fall(y) - 1e-3
            || (fall(x) - fall(y)).abs() <= 1e-3 && x.pipe.outer_mm > y.pipe.outer_mm + 0.1
        {
            i
        } else {
            b
        }
    })
}

/// The maker's reducers from `small` up to `big`, mm: one where the
/// catalogue has it, else the fewest that go up step by step; none
/// where the catalogue has no way.
fn reducer_chain(t: &PipeType, small: f64, big: f64) -> Option<Vec<&CatalogueFitting>> {
    let near = |a: f64, b: f64| (a - b).abs() < 0.6;
    let mut paths: Vec<(f64, Vec<&CatalogueFitting>)> = vec![(small, vec![])];
    for _ in 0..4 {
        let mut next = vec![];
        for (at, path) in &paths {
            for f in t.fittings.iter().filter(|f| f.kind == "Reducer") {
                let Some(d2) = f.d2 else { continue };
                if near(d2, *at) && f.d1 > *at + 0.6 && f.d1 < big + 0.6 {
                    let mut p = path.clone();
                    p.push(f);
                    if near(f.d1, big) {
                        return Some(p);
                    }
                    if !next.iter().any(|(s, _): &(f64, Vec<_>)| near(*s, f.d1)) {
                        next.push((f.d1, p));
                    }
                }
            }
        }
        if next.is_empty() {
            return None;
        }
        paths = next;
    }
    None
}

/// The steepest elbow a drain turns by (Sokol, Peráčková: Hydraulic
/// Conditions in Foul Water Stacks, PPME 67(2) 2023: a change of
/// direction of more than 45° makes a hydraulic jump; Wavin AS+ manual
/// 2019 p. 10: the stack's foot two 45° elbows; George 2026-12-09:
/// "odbočky riešiť viac 45°").
pub const DRAIN_MAX_ELBOW: f64 = 45.0;

/// The maker's elbows of size `d` turning a drain by `dev` degrees, with
/// `gentle` (a stack's foot or offset) none steeper than
/// [`DRAIN_MAX_ELBOW`] where they can be: one where the
/// catalogue has that angle (within 3°), else the fewest that add up to
/// it (15° + 30°, 45° + 45° for a square turn), else the same with
/// steeper ones, else the nearest one; without a catalogue the standard
/// angles the same way.
fn elbow_set(
    t: Option<&PipeType>,
    d: f64,
    dev: f64,
    gentle: bool,
) -> Vec<(f64, Option<&CatalogueFitting>)> {
    let mut have: Vec<&CatalogueFitting> = vec![];
    if let Some(t) = t {
        for f in t
            .fittings
            .iter()
            .filter(|f| f.kind == "Elbow" && (f.d1 - d).abs() < 0.6 && f.angle.is_some())
        {
            if !have.iter().any(|g| g.angle == f.angle) {
                have.push(f);
            }
        }
    }
    let ang = |f: Option<&CatalogueFitting>, std: f64| f.and_then(|f| f.angle).unwrap_or(std);
    // the angles to choose from: the catalogue's, else the standard ones
    // (drainage has no square elbow)
    let choice: Vec<(f64, Option<&CatalogueFitting>)> = if have.is_empty() {
        [87.0, 45.0, 30.0, 15.0]
            .iter()
            .map(|a| (*a, None))
            .collect()
    } else {
        have.iter().map(|f| (ang(Some(f), 0.0), Some(*f))).collect()
    };
    // the fewest of `from` adding up to the turn within 3°, the closest
    fn fewest<'a>(
        from: &[(f64, Option<&'a CatalogueFitting>)],
        dev: f64,
    ) -> Option<Vec<(f64, Option<&'a CatalogueFitting>)>> {
        let mut best: Option<(usize, f64, Vec<usize>)> = None;
        let n = from.len();
        let mut try_set = |set: Vec<usize>| {
            let sum: f64 = set.iter().map(|&i| from[i].0).sum();
            let off = (sum - dev).abs();
            if off <= 3.0
                && best
                    .as_ref()
                    .is_none_or(|(k, o, _)| set.len() < *k || set.len() == *k && off < *o)
            {
                best = Some((set.len(), off, set));
            }
        };
        for i in 0..n {
            try_set(vec![i]);
            for j in i..n {
                try_set(vec![i, j]);
                for k in j..n {
                    try_set(vec![i, j, k]);
                }
            }
        }
        best.map(|(_, _, set)| {
            let mut v: Vec<(f64, Option<&CatalogueFitting>)> =
                set.into_iter().map(|i| from[i]).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        })
    }
    let gentle: Vec<(f64, Option<&CatalogueFitting>)> = choice
        .iter()
        .copied()
        .filter(|(a, _)| !gentle || *a <= DRAIN_MAX_ELBOW + 0.5)
        .collect();
    if let Some(v) = fewest(&gentle, dev).or_else(|| fewest(&choice, dev)) {
        return v;
    }
    let one = choice
        .iter()
        .copied()
        .min_by(|a, b| (a.0 - dev).abs().total_cmp(&(b.0 - dev).abs()))
        .unwrap_or((dev.round(), None));
    vec![one]
}

/// The reducers from `small` up to `big`: of make `t`, else of
/// `other`, else a reducer by its sizes
fn reducers_of(
    out: &mut Vec<DrainPart>,
    t: Option<&PipeType>,
    other: Option<&PipeType>,
    arm: usize,
    small: f64,
    big: f64,
) {
    let material = t.map_or("", |t| t.material.as_str());
    match t
        .and_then(|t| reducer_chain(t, small, big))
        .or_else(|| other.and_then(|t| reducer_chain(t, small, big)))
    {
        Some(chain) => {
            for f in chain {
                let d2 = f.d2.unwrap_or(f.d1);
                out.push(DrainPart {
                    kind: FittingKind::Reducer,
                    arm: Some(arm),
                    mark: format!("R{}/{}", sk(d2), sk(f.d1)),
                    label: format!("{} d{}/{}", f.name, sk(f.d1), sk(d2)),
                    code: f.code.clone(),
                    d: vec![f.d1, d2],
                    angle: None,
                });
            }
        }
        None => out.push(DrainPart {
            kind: FittingKind::Reducer,
            arm: Some(arm),
            mark: format!("R{}/{}", sk(small), sk(big)),
            label: format!("Redukcia {material} {}/{}", sk(big), sk(small)),
            code: String::new(),
            d: vec![big, small],
            angle: None,
        }),
    }
}

/// The pieces a drain node of two to four pipes is put together from
/// (see [`DrainPart`]); `o` is the arm the water leaves by.
fn drain_parts(list: &[End], o: usize) -> Vec<DrainPart> {
    let t = pipe_types::by_id(&list[0].pipe.pipe_type);
    // each arm's own make (two drains of different makes, see
    // [`drain_mates`])
    let type_of = |i: usize| pipe_types::by_id(&list[i].pipe.pipe_type);
    let mut out = vec![];
    let reducers = |out: &mut Vec<DrainPart>, arm: usize, small: f64, big: f64| {
        reducers_of(out, type_of(arm).or(t), t, arm, small, big)
    };
    // a stack's foot, top or offset: elbows of 45° at most (Sokol,
    // Peráčková 2023; Wavin AS+ manual 2019); a pipe set to it (George
    // 2026-12-10: "2×45° daj na výber") always, one set against it never
    let gentle = if list.iter().any(|x| x.pipe.turn45 == Some(true)) {
        true
    } else if list.iter().any(|x| x.pipe.turn45 == Some(false)) {
        false
    } else {
        list.iter().any(|x| x.dir.z.abs() > 0.7)
    };
    let elbows = |out: &mut Vec<DrainPart>, arm: usize, d: f64, dev: f64| {
        let t = type_of(arm).or(t);
        let material = t.map_or("", |t| t.material.as_str());
        for (a, f) in elbow_set(t, d, dev, gentle) {
            out.push(DrainPart {
                kind: FittingKind::Elbow,
                arm: Some(arm),
                mark: format!("{}°", sk(a)),
                label: match f {
                    Some(f) => format!("{} d{}", f.name, sk(d)),
                    None => format!("Koleno {}° {material} {}", sk(a), sk(d)),
                },
                code: f.map(|f| f.code.clone()).unwrap_or_default(),
                d: vec![d],
                angle: Some(a),
            });
        }
    };
    match list {
        [x, y] => {
            let (ox, oy) = (x.pipe.outer_mm, y.pipe.outer_mm);
            // the smaller pipe's side, else the one the water comes from
            let small = if (ox - oy).abs() > 0.1 {
                if ox < oy {
                    0
                } else {
                    1
                }
            } else {
                1 - o.min(1)
            };
            if (ox - oy).abs() > 0.1 {
                reducers(&mut out, small, ox.min(oy), ox.max(oy));
            }
            let th = x.dir.dot(y.dir).clamp(-1.0, 1.0).acos();
            let dev = 180.0 - th.to_degrees();
            // a drain turning where it changes size: the elbow of the
            // smaller size in the reducer (drainage has no reducing elbow);
            // from one make into another the elbows of the pipe the water
            // goes on in, its size (a stack's foot in the ground: the
            // ground pipe's, at least DN 100 there), the reducer on the
            // pipe the water comes from
            if dev > 5.0 && bend(x.pipe, y.pipe, x.len, y.len, th).is_none() {
                if x.pipe.pipe_type != y.pipe.pipe_type {
                    let o = o.min(1);
                    elbows(&mut out, o, list[o].pipe.outer_mm, dev);
                } else {
                    elbows(&mut out, small, ox.min(oy), dev);
                }
            }
        }
        [_, _, _] => {
            let (ri, rj, bi) = run_of(list);
            let (oi, oj) = (list[ri].pipe.outer_mm, list[rj].pipe.outer_mm);
            let main = oi.max(oj);
            let b = list[bi].pipe.outer_mm;
            // the branch fitting is the run's make: a KG run in the ground
            // takes an AS+ branch by KG's own branch, the AS+ pipe (or its
            // reducer) in its socket (see [`drain_mates`])
            let wide = if (oi - oj).abs() > 0.1 {
                if oi > oj {
                    ri
                } else {
                    rj
                }
            } else if o == rj {
                rj
            } else {
                ri
            };
            let t = type_of(wide).or(t);
            let material = t.map_or("", |t| t.material.as_str());
            // the run narrower on one side: reducers up to the branch's
            if (oi - oj).abs() > 0.1 {
                let s = if oi < oj { ri } else { rj };
                reducers(&mut out, s, oi.min(oj), main);
            }
            let angle_to = |r: usize| {
                list[bi]
                    .dir
                    .dot(list[r].dir)
                    .clamp(-1.0, 1.0)
                    .acos()
                    .to_degrees()
            };
            // a stack's branch: its angle to the nearer way of the run; on
            // a lying run the angle to the run upstream, the way a 45°
            // branch takes the water in
            let stack = list[ri].dir.z.abs() > 0.7 || list[rj].dir.z.abs() > 0.7;
            let up = if o == ri {
                Some(rj)
            } else if o == rj {
                Some(ri)
            } else {
                None
            };
            // which way the run flows: it falls, or it widens
            let fall = |e: &End| e.dir.z * e.len;
            let flows = (fall(&list[ri]) - fall(&list[rj])).abs() > 1e-3 || (oi - oj).abs() > 0.1;
            let br = match up {
                Some(u) if !stack && flows => angle_to(u),
                _ => angle_to(ri).min(angle_to(rj)),
            };
            // the maker's branch of the run's size: the branch's own size,
            // else the next larger with reducers on it; its angle the
            // drawn one, else 45° and elbows on the branch pipe
            let tees: Vec<&CatalogueFitting> = t.map_or(vec![], |t| {
                t.fittings
                    .iter()
                    .filter(|f| {
                        f.kind == "Tee"
                            && (f.d1 - main).abs() < 0.6
                            && f.d2.is_some_and(|d2| d2 > b - 0.6)
                            && f.angle.is_some()
                    })
                    .collect()
            });
            let d2 = tees.iter().filter_map(|f| f.d2).fold(f64::MAX, f64::min);
            let fit: Vec<&CatalogueFitting> = tees
                .into_iter()
                .filter(|f| f.d2.is_some_and(|x| (x - d2).abs() < 0.6))
                .collect();
            let ang = |f: &CatalogueFitting| f.angle.unwrap_or(90.0);
            // a lying run takes its branches at 45° wherever the maker has
            // one (George 2026-12-09: "odbočky treba riešiť viac 45°"), the
            // turn left in elbows on the branch; a stack the drawn angle
            // (its fitting is the drainage settings' choice)
            let at45 = || fit.iter().copied().find(|f| (ang(f) - 45.0).abs() < 0.1);
            let drawn = || fit.iter().copied().find(|f| (ang(f) - br).abs() <= 3.0);
            let pick = if stack {
                drawn().or_else(at45)
            } else {
                at45().or_else(drawn)
            };
            let pick = pick.or_else(|| {
                fit.iter()
                    .copied()
                    .min_by(|x, y| (ang(x) - br).abs().total_cmp(&(ang(y) - br).abs()))
            });
            match pick {
                Some(f) => {
                    if d2 > b + 0.1 {
                        reducers(&mut out, bi, b, d2);
                    }
                    out.push(DrainPart {
                        kind: FittingKind::Branch,
                        arm: None,
                        mark: format!("O{}/{}", sk(f.d1), sk(d2)),
                        label: format!(
                            "{} d{}{}",
                            f.name,
                            sk(f.d1),
                            if (d2 - f.d1).abs() > 0.1 {
                                format!("/{}", sk(d2))
                            } else {
                                String::new()
                            }
                        ),
                        code: f.code.clone(),
                        d: vec![f.d1, d2],
                        angle: f.angle,
                    });
                    let turn = (br - ang(f)).abs();
                    if turn > 3.0 {
                        elbows(&mut out, bi, b, turn);
                    }
                }
                None => {
                    let od = if br < 60.0 || !stack { 45.0 } else { 87.0 };
                    out.push(DrainPart {
                        kind: FittingKind::Branch,
                        arm: None,
                        mark: format!("O{}/{}", sk(main), sk(b)),
                        label: format!(
                            "Odbočka {}° {material} {}",
                            sk(od),
                            if b < main - 0.1 {
                                format!("{}/{}", sk(main), sk(b))
                            } else {
                                sk(main)
                            }
                        ),
                        code: String::new(),
                        d: vec![main, b],
                        angle: Some(od),
                    });
                    if (br - od).abs() > 3.0 {
                        elbows(&mut out, bi, b, (br - od).abs());
                    }
                }
            }
        }
        [_, _, _, _] => double_parts(list, o, &mut out, &reducers, &elbows),
        _ => {}
    }
    out
}

/// What kind of double branch two branches off one run make: across
/// each other (a double branch), at a right angle (a corner branch), or
/// neither (no maker's piece: two branches at different heights).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Double {
    Opposite,
    Corner,
}

/// Two branches `a`, `b` off a run along `run`: their arrangement round
/// it (see [`Double`]), seen along the run, and how far the branches are
/// off that piece's own
/// angle round the run, degrees: a branch up to 45° off comes in by an
/// elbow on it (George 2026-12-11: his condensate D50 into K2 160° from
/// the WC branch; the fitter turns it in by a 15° or 30° elbow).
fn double_turn(run: DVec3, a: DVec3, b: DVec3) -> Option<(Double, f64)> {
    let flat = |v: DVec3| (v - run * v.dot(run)).normalize_or_zero();
    let (fa, fb) = (flat(a), flat(b));
    if fa == DVec3::ZERO || fb == DVec3::ZERO {
        return None;
    }
    let ang = fa.dot(fb).clamp(-1.0, 1.0).acos().to_degrees();
    if ang >= 135.0 {
        Some((Double::Opposite, 180.0 - ang))
    } else if (ang - 90.0).abs() < 45.0 {
        Some((Double::Corner, (ang - 90.0).abs()))
    } else {
        None
    }
}

/// Is a maker's branch piece of that arrangement: "Odbočka dvojitá"
/// (also "so zaoblením"), "Odbočka (dvojitá) rohová"; neither the
/// panel-building, shaft, parallel, ball, Sovent nor vent ones.
fn double_kind(name: &str) -> Option<Double> {
    let n = name.to_lowercase();
    if ["panel", "šacht", "paralel", "guľov", "sovent", "privzduš"]
        .iter()
        .any(|w| n.contains(w))
    {
        return None;
    }
    if n.contains("rohov") {
        Some(Double::Corner)
    } else if n.contains("dvojit") {
        Some(Double::Opposite)
    } else {
        None
    }
}

/// Adds a node's pieces on an arm: (pieces, arm, one size, the other or
/// the turn).
type AddParts<'a> = dyn Fn(&mut Vec<DrainPart>, usize, f64, f64) + 'a;

/// The pieces of a node of four drain pipes: a run and two branches
/// joining it at one point, a maker's double or corner branch (Wavin
/// AS+ "Odbočka dvojitá 87°" 110/110/110, "Odbočka dvojitá rohová 87°";
/// SiTech+ "Odbočka dvojitá", "Odbočka rohová") with reducers on a
/// smaller branch and elbows where a branch comes in at another angle.
/// Where the maker has no such piece (the branches neither across nor at
/// a right angle, or no size) the node is a branch "bez výrobku", no
/// code: [`drain_checks`] asks for the branches at different heights.
fn double_parts(
    list: &[End],
    o: usize,
    out: &mut Vec<DrainPart>,
    reducers: &AddParts,
    elbows: &AddParts,
) {
    // the run: the two most nearly in line, the water's way out among
    // them where it can be
    let mut pairs: Vec<(usize, usize)> = vec![];
    for i in 0..4 {
        for j in i + 1..4 {
            pairs.push((i, j));
        }
    }
    let straight = |p: &(usize, usize)| list[p.0].dir.dot(list[p.1].dir);
    let best = pairs.iter().copied().fold(pairs[0], |b, x| {
        if straight(&x) < straight(&b) - 1e-6 {
            x
        } else {
            b
        }
    });
    let (ri, rj) = best;
    let br: Vec<usize> = (0..4).filter(|&i| i != ri && i != rj).collect();
    let (b1, b2) = (br[0], br[1]);
    let (oi, oj) = (list[ri].pipe.outer_mm, list[rj].pipe.outer_mm);
    let main = oi.max(oj);
    let wide = if (oi - oj).abs() > 0.1 {
        if oi > oj {
            ri
        } else {
            rj
        }
    } else if o == rj {
        rj
    } else {
        ri
    };
    let t = pipe_types::by_id(&list[wide].pipe.pipe_type);
    let material = t.map_or("", |t| t.material.as_str());
    if (oi - oj).abs() > 0.1 {
        let s = if oi < oj { ri } else { rj };
        reducers(out, s, oi.min(oj), main);
    }
    let stack = list[ri].dir.z.abs() > 0.7 || list[rj].dir.z.abs() > 0.7;
    // each branch's angle to the run: on a stack to its nearer way, on a
    // lying run to the run upstream
    let up = if o == ri { rj } else { ri };
    let angle_to = |b: usize, r: usize| {
        list[b]
            .dir
            .dot(list[r].dir)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    };
    let ang = |b: usize| {
        if stack {
            angle_to(b, ri).min(angle_to(b, rj))
        } else {
            angle_to(b, up)
        }
    };
    let run_dir = (list[ri].dir - list[rj].dir).normalize_or_zero();
    let turn = double_turn(run_dir, list[b1].dir, list[b2].dir);
    let kind = turn.map(|(k, _)| k);
    // the branch turned in by an elbow where the two are off the piece's
    // angle: the smaller one, of two alike the second
    let off = turn.map_or(0.0, |(_, t)| t);
    let bent = if list[b1].pipe.outer_mm < list[b2].pipe.outer_mm - 0.1 {
        b1
    } else {
        b2
    };
    let bd = list[b1].pipe.outer_mm.max(list[b2].pipe.outer_mm);
    let drawn = (ang(b1) + ang(b2)) / 2.0;
    let fits: Vec<&CatalogueFitting> = t.map_or(vec![], |t| {
        t.fittings
            .iter()
            .filter(|f| {
                f.kind == "Branch"
                    && kind.is_some()
                    && double_kind(&f.name) == kind
                    && (f.d1 - main).abs() < 0.6
                    && f.d2.is_some_and(|d2| d2 > bd - 0.6)
            })
            .collect()
    });
    let d2 = fits.iter().filter_map(|f| f.d2).fold(f64::MAX, f64::min);
    let fa = |f: &CatalogueFitting| f.angle.unwrap_or(87.0);
    let pick = fits
        .iter()
        .copied()
        .filter(|f| f.d2.is_some_and(|x| (x - d2).abs() < 0.6))
        .min_by(|x, y| {
            // a lying run's at 45° where the maker has one, a stack's at
            // the drawn angle
            let key = |f: &CatalogueFitting| {
                if !stack && (fa(f) - 45.0).abs() < 0.1 {
                    -1.0
                } else {
                    (fa(f) - drawn).abs()
                }
            };
            key(x).total_cmp(&key(y))
        });
    let (mark_d, label, code, angle) = match pick {
        Some(f) => (
            d2,
            format!("{} d{}/{}/{}", f.name, sk(f.d1), sk(d2), sk(d2)),
            f.code.clone(),
            fa(f),
        ),
        None => {
            let a = if stack { 87.0 } else { 45.0 };
            (
                bd,
                format!(
                    "Odbočka {} {}° {material} {}/{}/{} (výrobca ju nemá)",
                    if kind == Some(Double::Corner) {
                        "rohová"
                    } else {
                        "dvojitá"
                    },
                    sk(a),
                    sk(main),
                    sk(bd),
                    sk(bd)
                ),
                String::new(),
                a,
            )
        }
    };
    out.push(DrainPart {
        kind: FittingKind::Branch,
        arm: None,
        mark: format!("O{}/{}/{}", sk(main), sk(mark_d), sk(mark_d)),
        label,
        code,
        d: vec![main, mark_d, mark_d],
        angle: Some(angle),
    });
    for b in [b1, b2] {
        let d = list[b].pipe.outer_mm;
        if mark_d > d + 0.1 {
            reducers(out, b, d, mark_d);
        }
        let turn = (ang(b) - angle).abs();
        if turn > 3.0 {
            elbows(out, b, d, turn);
        }
        if b == bent && off > 3.0 && pick.is_some() {
            elbows(out, b, d, off);
        }
    }
}

/// Where drain pipes may end open: the fixtures' connections (in plan,
/// with their height) and the valves on drain pipes (a vent head, an air
/// admittance valve, a roof outlet, a cleanout).
pub struct FreeEnds {
    connections: Vec<DVec3>,
    valves: Vec<DVec3>,
    /// The fixtures' and devices' drain outlets, and a drip funnel's or
    /// condensate trap's on a drain pipe's end (HL21's DN32).
    outlets: Vec<Outlet>,
}

/// A drain outlet a pipe's free end may take.
struct Outlet {
    at: DVec3,
    /// Its outside diameter, mm: the connector's (a device's hose), the
    /// funnel's.
    d: f64,
    /// A drip funnel's or condensate trap's on a drain pipe.
    funnel: bool,
    /// The fixture it is of: its trap gives the pipe the outlet of the
    /// pipe's size where it comes in two ([`fixturespec::outlet_of`]).
    object: Option<ElementId>,
}

/// A fixture's drain outlet DN as the drain pipe it matches, outside
/// diameter mm: DN 100 a D110, DN 70 a D75, DN 150 a D160 (the drain
/// sizes of STN EN 12056-2 tab. 4 / the makers' pipes); DN 40, 50 their
/// own.
pub fn outlet_d(dn: f64) -> f64 {
    match dn.round() as i64 {
        100 => 110.0,
        70 => 75.0,
        150 => 160.0,
        _ => dn,
    }
}

/// The places drain pipes may end without a plug (see [`FreeEnds`]).
pub fn free_ends(model: &Model) -> FreeEnds {
    let mut connections = vec![];
    let mut valves = vec![];
    let mut outlets = vec![];
    for e in model.iter() {
        match &e.kind {
            ElementKind::Object(o) => {
                let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
                for c in creabim_core::fixture::connectors(model, e) {
                    connections.push(c.at + DVec3::Z * floor);
                    if c.kind == creabim_core::fixture::ConnKind::K {
                        outlets.push(Outlet {
                            at: c.at + DVec3::Z * floor,
                            d: outlet_d(c.dn),
                            funnel: false,
                            object: Some(e.id),
                        });
                    }
                }
            }
            ElementKind::Valve(v) => {
                if let Some(ElementKind::Pipe(p)) = model.get(v.pipe).map(|h| &h.kind) {
                    if is_drain(p.kind()) {
                        let z = model.level(p.level).map_or(0.0, |l| l.elevation);
                        valves.push(v.at(p) + DVec3::Z * z);
                        // a drip funnel or condensate trap at a pipe's
                        // end: the pipe takes its outlet
                        if v.kind == "kondenzat" {
                            if let Some(x) =
                                crate::drainacc::chosen(&v.kind, p.outer_mm, v.product.as_deref())
                            {
                                let d = x
                                    .fits
                                    .iter()
                                    .copied()
                                    .filter(|f| *f <= p.outer_mm + 0.6)
                                    .fold(0.0, f64::max);
                                let d = if d > 0.0 {
                                    d
                                } else {
                                    x.fits.first().copied().unwrap_or(p.outer_mm)
                                };
                                outlets.push(Outlet {
                                    at: v.at(p) + DVec3::Z * z,
                                    d,
                                    funnel: true,
                                    object: None,
                                });
                            }
                        }
                    }
                }
            }
            // a downpipe's foot: the rainwater pipe drawn on from it
            // takes the downpipe there, no plug (George 2026-12-13)
            ElementKind::Flashing(f) => {
                if let creabim_core::flashing::FlashingItem::Downpipe(d) = &f.item {
                    if let Some(foot) = creabim_core::flashing::downpipe_path(model, d).last() {
                        connections.push(*foot);
                    }
                }
            }
            _ => {}
        }
    }
    FreeEnds {
        connections,
        valves,
        outlets,
    }
}

/// The outlet a drain pipe of `pipe` mm with its free end at `pos` takes:
/// a drip funnel's on it, else a fixture's there (its trap's, see
/// [`fixturespec::outlet_of`]); its outside diameter, mm.
fn outlet_at(model: &Model, free: &FreeEnds, pos: DVec3, pipe: f64) -> Option<f64> {
    let near =
        |q: &DVec3| q.truncate().distance(pos.truncate()) < 0.05 && (q.z - pos.z).abs() < 0.3;
    // the funnel's first (it stands between the device and the pipe)
    let find = |funnel: bool| {
        free.outlets
            .iter()
            .find(|o| o.funnel == funnel && near(&o.at))
    };
    if let Some(o) = find(true) {
        return Some(o.d);
    }
    let o = find(false)?;
    let trap = o
        .object
        .and_then(|id| model.get(id))
        .and_then(|e| crate::fixturespec::outlet_of(model, e, pipe));
    Some(trap.unwrap_or(o.d))
}

/// The pieces a drain pipe of make `t` and outside diameter `big` takes a
/// fixture's or a funnel's outlet `d` by (George 2026-12-10: "korektne
/// realne doplnat tvarovky"): the maker's reducers where it has them
/// (SiTech+ R50/40), else its connection piece with the seal for a
/// siphon's 1½" or 1¼" pipe in its 53 mm socket (Wavin AS+ manual 2019
/// p. 25 "Připojovací kus" DN50 Ds2 53, p. 31 "Těsnicí manžeta 1½" /
/// 1¼" 53 mm"); none where the outlet is the pipe's size, or wider (the
/// pipe too small: [`drain_checks`]), or a device's hose under DN 32
/// (it needs a drip funnel: [`drain_checks`]).
pub fn outlet_parts(t: Option<&PipeType>, big: f64, d: f64, arm: usize) -> Vec<DrainPart> {
    let mut out = vec![];
    if d >= big - 0.6 || d < 31.5 {
        return out;
    }
    if let Some(t) = t {
        if reducer_chain(t, d, big).is_some() {
            reducers_of(&mut out, Some(t), None, arm, d, big);
            return out;
        }
        let acc = |what: &str, d2: Option<f64>| {
            t.fittings.iter().find(|f| {
                f.kind == "Accessory"
                    && f.name.contains(what)
                    && (f.d1 - big).abs() < 0.6
                    && d2.is_none_or(|d2| f.d2.is_some_and(|x| (x - d2).abs() < 0.6))
            })
        };
        if let (Some(kus), Some(seal)) = (acc("Pripájací kus", None), acc("manžeta", Some(d))) {
            out.push(DrainPart {
                kind: FittingKind::Reducer,
                arm: Some(arm),
                mark: format!("R{}/{}", sk(d), sk(big)),
                label: format!("{} d{}", kus.name, sk(big)),
                code: kus.code.clone(),
                d: vec![big, d],
                angle: None,
            });
            out.push(DrainPart {
                kind: FittingKind::Transition,
                arm: Some(arm),
                mark: String::new(),
                label: seal.name.clone(),
                code: seal.code.clone(),
                d: vec![big, d],
                angle: None,
            });
            return out;
        }
    }
    reducers_of(&mut out, t, None, arm, d, big);
    out
}

/// Does a drain pipe's free end at `pos` take a plug: its upper end (the
/// pipe falls away from it, not steeply: a stack's top takes a vent head),
/// with no fixture's connection under or by it and no valve on it.
fn is_plugged(free: &FreeEnds, pos: DVec3, x: &End) -> bool {
    if !is_drain(x.pipe.kind()) || x.dir.z.abs() > 0.7 || x.dir.z * x.len > -0.002 {
        return false;
    }
    let near = |q: &DVec3| q.truncate().distance(pos.truncate()) < 0.15;
    !free.connections.iter().any(near)
        && !free
            .valves
            .iter()
            .any(|q| near(q) && (q.z - pos.z).abs() < 0.3)
}

/// Is a node's list of pipe ends one drain fitting: two to four drain
/// pipes of one make, or of makes put one into the other (see
/// [`drain_mates`]: a KG run in the ground with an AS+ branch, an AS+
/// stack into KG)?
fn drain_node(list: &[End]) -> bool {
    (2..=4).contains(&list.len())
        && list.iter().all(|x| is_drain(x.pipe.kind()))
        && list.iter().all(|x| {
            x.pipe.pipe_type == list[0].pipe.pipe_type || drain_mates(x.pipe, list[0].pipe)
        })
}

/// Are two drain pipes of different types joined straight, the end of
/// one (or of its reducer) into the other's socket, without a
/// transition piece: both drains of a type made for drainage, with the
/// same outside diameters. Wavin, Katalóg Vnitřní kanalizace 2018,
/// p. 172: "Propojení potrubí Wavin HT s kanalizací KG lze provést
/// přímo, neboť oba systémy jsou rozměrově kompatibilní"; p. 186:
/// SiTech+ "rozměrově kompatibilní s klasickým HT potrubím"; Wavin,
/// Kompatibilität Wavin AS zu AS+ (flyer): AS+ joins HT without adaptors
/// ("Verbinden von AS mit AS+/HT"). George 2026-12-10: an AS+ stack DN75
/// into KG 110 in the ground.
pub fn drain_mates(p: &Pipe, q: &Pipe) -> bool {
    let kanal = |p: &Pipe| {
        is_drain(p.kind())
            && pipe_types::by_id(&p.pipe_type).is_some_and(|t| t.media.contains(&Medium::Kanal))
    };
    p.pipe_type != q.pipe_type && kanal(p) && kanal(q)
}

/// The drains' fittings wider than D50 (George 2026-12-09: "pre
/// kanalizačné potrubia nad 50-ku"), each with its pipes' ends and the
/// pieces it is put together from.
pub fn drain_nodes(model: &Model) -> Vec<DrainNode> {
    drain_nodes_over(model, 50.1)
}

/// The drains' fittings of pipes wider than `min` mm: the plans' over
/// D50, the developed sections' all (George's ZTI.005 writes "R 50/40").
pub fn drain_nodes_over(model: &Model, min: f64) -> Vec<DrainNode> {
    let mut out = vec![];
    let free = free_ends(model);
    for (pos, list) in nodes(model).into_values() {
        if let [x] = list.as_slice() {
            if x.pipe.outer_mm > min && is_plugged(&free, pos, x) {
                let p = crate::drainacc::plug(x.pipe);
                let (a, _) = ends(model, x.pipe);
                out.push(DrainNode {
                    pos,
                    arms: vec![DrainArm {
                        pipe: x.id,
                        dir: x.dir,
                        len: x.len,
                        outer: x.pipe.outer_mm,
                        out: false,
                        n: if key(a) == key(pos) { 0 } else { 1 },
                    }],
                    parts: vec![DrainPart {
                        kind: FittingKind::Plug,
                        arm: Some(0),
                        mark: p.mark,
                        label: p.label,
                        code: p.code,
                        d: vec![x.pipe.outer_mm],
                        angle: None,
                    }],
                    branch: None,
                });
            } else if x.pipe.outer_mm > min && is_drain(x.pipe.kind()) {
                // a fixture's or a funnel's outlet into the pipe
                let parts = outlet_at(model, &free, pos, x.pipe.outer_mm)
                    .map(|d| {
                        outlet_parts(pipe_types::by_id(&x.pipe.pipe_type), x.pipe.outer_mm, d, 0)
                    })
                    .unwrap_or_default();
                if !parts.is_empty() {
                    let (a, _) = ends(model, x.pipe);
                    out.push(DrainNode {
                        pos,
                        arms: vec![DrainArm {
                            pipe: x.id,
                            dir: x.dir,
                            len: x.len,
                            outer: x.pipe.outer_mm,
                            out: true,
                            n: if key(a) == key(pos) { 0 } else { 1 },
                        }],
                        parts,
                        branch: None,
                    });
                }
            }
            continue;
        }
        if !drain_node(&list) {
            continue;
        }
        let big = list.iter().map(|x| x.pipe.outer_mm).fold(0.0, f64::max);
        if big <= min {
            continue;
        }
        let o = out_arm(&list);
        let mut parts = drain_parts(&list, o);
        if let Some((_, own)) = own_parts(model, pos, &list) {
            parts = own_drain_parts(&list, o, own, &parts);
        }
        if parts.is_empty() {
            continue;
        }
        let k = key(pos);
        let arms = list
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let (a, b) = ends(model, x.pipe);
                let n = if key(a) == k {
                    0
                } else if key(b) == k {
                    1
                } else {
                    2 + (a.distance(pos) * 100.0).round() as u32
                };
                DrainArm {
                    pipe: x.id,
                    dir: x.dir,
                    len: x.len,
                    outer: x.pipe.outer_mm,
                    out: i == o,
                    n,
                }
            })
            .collect();
        let branch = (list.len() == 3).then(|| run_of(&list).2);
        out.push(DrainNode {
            pos,
            arms,
            parts,
            branch,
        });
    }
    out
}

/// How far a node's pieces reach along its arm `i`, m (see
/// [`CatalogueFitting::z`]): the branch's laying length on that side, the
/// elbows', the reducers'; none where a piece's lengths are not
/// published.
fn reach(n: &DrainNode, i: usize, types: &[&PipeType]) -> Option<f64> {
    let z_of = |code: &str| -> Option<&Vec<f64>> {
        if code.is_empty() {
            return None;
        }
        types
            .iter()
            .flat_map(|t| t.fittings.iter())
            .find(|f| f.code == code)
            .map(|f| &f.z)
            .filter(|z| !z.is_empty())
    };
    let mut at = 0.0;
    for p in &n.parts {
        match p.kind {
            // a plug, a seal, a connection piece at an outlet: nothing
            // along the pipe that counts
            FittingKind::Plug | FittingKind::Transition => {}
            FittingKind::Reducer if p.arm == Some(i) => {
                if n.arms.len() == 1 {
                    continue;
                }
                at += z_of(&p.code)?.first().copied()? / 1000.0;
            }
            FittingKind::Branch | FittingKind::Tee => {
                let z = z_of(&p.code)?;
                let o = n.arms.iter().position(|a| a.out)?;
                let side = if i == o {
                    0
                } else if n.branch == Some(i)
                    || n.arms.len() == 4 && {
                        // a double branch's branches: not in line with the
                        // way out
                        n.arms[i].dir.dot(n.arms[o].dir) > -0.9
                    }
                {
                    1
                } else {
                    2
                };
                at += z.get(side).copied()? / 1000.0;
            }
            _ => {}
        }
    }
    // the elbows: one at a corner of two pipes, its socket upstream and
    // spigot downstream; two (2 × 45°) with the piece between them, the
    // corner off the crossing; on a branch their way along it
    let elbows: Vec<&DrainPart> = n
        .parts
        .iter()
        .filter(|p| p.kind == FittingKind::Elbow)
        .collect();
    if elbows.is_empty() {
        return Some(at);
    }
    let zs: Vec<(&Vec<f64>, f64)> = elbows
        .iter()
        .map(|p| Some((z_of(&p.code)?, p.angle?)))
        .collect::<Option<_>>()?;
    if n.arms.len() == 2 {
        let out = n.arms[i].out;
        match zs.as_slice() {
            [(z, _)] => at += z.get(if out { 0 } else { 1 }).copied()? / 1000.0,
            [(za, aa), (zb, ab)] => {
                // A upstream, B downstream: A's spigot in B's socket
                let s = (za.first()? + zb.get(1)?) / 1000.0;
                let (ra, rb) = (aa.to_radians(), ab.to_radians());
                let k = (ra + rb).sin();
                if k.abs() < 1e-6 {
                    return None;
                }
                at += if out {
                    zb.first()? / 1000.0 + s * ra.sin() / k
                } else {
                    za.get(1)? / 1000.0 + s * rb.sin() / k
                };
            }
            _ => return None,
        }
    } else if elbows.iter().all(|p| p.arm == Some(i)) {
        for (z, _) in &zs {
            at += (z.first()? + z.get(1)?) / 1000.0;
        }
    }
    Some(at)
}

/// How a drain node's pieces sit on its arm `i`, as a section or the 3D
/// model draws them (George 2026-12-12: "trošku reálnejšie by to chcelo
/// kresliť tie tvarovky"): out to `reach` m from the node the fittings'
/// own body (their laying lengths, the maker's z), then the joint's
/// socket `socket` m deep, `socket_d` m across, `from`..`to` m along the
/// arm. A reducer on the arm is `reducer` m long. None where the maker
/// publishes no laying lengths or socket for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmLook {
    pub reach: f64,
    pub from: f64,
    pub to: f64,
    pub socket_d: f64,
    pub reducer: Option<f64>,
}

pub fn arm_look(model: &Model, n: &DrainNode, i: usize) -> Option<ArmLook> {
    if n.arms.len() < 2 {
        return None;
    }
    let pipe_of = |id: ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Pipe(p)) => Some(p),
        _ => None,
    };
    let mut types: Vec<&'static PipeType> = vec![];
    for a in &n.arms {
        if let Some(t) = pipe_of(a.pipe).and_then(|p| pipe_types::by_id(&p.pipe_type)) {
            if !types.iter().any(|x| x.id == t.id) {
                types.push(t);
            }
        }
    }
    let arm = n.arms.get(i)?;
    let t = pipe_types::by_id(&pipe_of(arm.pipe)?.pipe_type)?;
    let size = t
        .sizes
        .iter()
        .find(|s| (s.outer_mm - arm.outer).abs() < 0.6)?;
    let (depth, across) = (size.socket_mm? / 1000.0, size.socket_outer_mm? / 1000.0);
    let reach = reach(n, i, &types)?;
    // the water leaves by the spigot, into the next pipe's socket round
    // it; it comes in by the fitting's own socket
    let (from, to) = if !arm.out || t.z_spigot_out_of_socket {
        (reach, reach + depth)
    } else {
        (reach - depth, reach)
    };
    let reducer = n
        .parts
        .iter()
        .find(|p| p.kind == FittingKind::Reducer && p.arm == Some(i))
        .and_then(|p| {
            types
                .iter()
                .flat_map(|t| t.fittings.iter())
                .find(|f| f.code == p.code)
        })
        .and_then(|f| f.z.first().copied())
        .map(|z| z / 1000.0);
    Some(ArmLook {
        reach,
        from: from.max(0.0),
        to,
        socket_d: across,
        reducer,
    })
}

/// Where a too short piece between the nodes `n` (its arm `i`) and `m`
/// (arm `j`) is put right by moving one of them `short` on, keeping what
/// each is put together from: along a lying run the downstream node on
/// along it (the pipe it leaves by long enough); along a stack the lower
/// branch down or the upper one up, so long as their lying branch pipes
/// still fall towards the stack and turn no more than 3° (the same
/// fitting). None where neither fits: the drawing wants changing (two
/// branches too close on a stack: one of them under the other's
/// fitting). (from, to, the pipe moved whole), m in the model.
fn lengthened(
    n: &DrainNode,
    i: usize,
    m: &DrainNode,
    j: usize,
    short: f64,
) -> Option<(DVec3, DVec3, Option<ElementId>)> {
    let piece = (m.pos - n.pos).normalize_or_zero();
    // a lying arm's fall towards its node after the node moves by `dz`,
    // and before: atan of each
    let falls = |x: &DrainNode, skip: usize, dz: f64| -> bool {
        x.arms.iter().enumerate().all(|(k, a)| {
            if k == skip || a.dir.z.abs() > 0.7 {
                return true;
            }
            let h = a.len * a.dir.truncate().length();
            if h < 1e-6 {
                return false;
            }
            let rise = a.dir.z * a.len;
            let (now, then) = ((rise / h).atan(), ((rise - dz) / h).atan());
            then > 0.01f64.atan() - 1e-9 && (then - now).abs() <= 3f64.to_radians()
        })
    };
    if piece.z.abs() > 0.7 {
        // a stack: the lower node down, else the upper one up
        let (lo, lj, hi, hj) = if n.pos.z < m.pos.z {
            (n, i, m, j)
        } else {
            (m, j, n, i)
        };
        let room_below = lo
            .arms
            .iter()
            .enumerate()
            .filter(|(k, a)| *k != lj && a.dir.z < -0.7)
            .map(|(_, a)| a.len)
            .fold(0.0, f64::max);
        if room_below > short + 0.05 && falls(lo, lj, -short) {
            return Some((lo.pos, lo.pos - DVec3::Z * short, None));
        }
        let room_above = hi
            .arms
            .iter()
            .enumerate()
            .filter(|(k, a)| *k != hj && a.dir.z > 0.7)
            .map(|(_, a)| a.len)
            .fold(0.0, f64::max);
        if room_above > short + 0.05 && falls(hi, hj, short) {
            return Some((hi.pos, hi.pos + DVec3::Z * short, None));
        }
        return None;
    }
    // a lying run: the downstream node on, away from the upstream one;
    // where the water turns off there, the pipe it leaves by moved off
    // sideways whole (as one drags it), else the node on along it
    let (up, down, dj) = if n.arms[i].out { (n, m, j) } else { (m, n, i) };
    let away = (down.pos - up.pos).normalize_or_zero();
    let to = down.pos + away * short;
    let o = down.arms.iter().position(|b| b.out)?;
    if o == dj {
        return None;
    }
    let b = &down.arms[o];
    if b.dir.dot(away) > 0.99 {
        return (b.len > short + 0.05).then_some((down.pos, to, None));
    }
    // only the pipe's own end at the node (not a run going on through it)
    (b.n <= 1).then_some((down.pos, to, Some(b.pipe)))
}

/// The pieces of drain pipe between two fittings shorter than the/// The pieces of drain pipe between two fittings shorter than the
/// fittings' laying lengths (see [`DrainCheck::Short`]); only where the
/// maker publishes them (Wavin AS+, manual 2019 pp. 24–26).
pub fn short_pieces(model: &Model) -> Vec<DrainCheck> {
    let mut out = vec![];
    let dn = drain_nodes_over(model, 0.0);
    let at_key: BTreeMap<[i64; 3], usize> = dn
        .iter()
        .enumerate()
        .map(|(k, n)| (key(n.pos), k))
        .collect();
    let all = nodes(model);
    let pipe_of = |id: ElementId| match model.get(id).map(|e| &e.kind) {
        Some(ElementKind::Pipe(p)) => Some(p),
        _ => None,
    };
    let types_at = |n: &DrainNode| -> Vec<&'static PipeType> {
        let mut v: Vec<&'static PipeType> = vec![];
        for a in &n.arms {
            if let Some(t) = pipe_of(a.pipe).and_then(|p| pipe_types::by_id(&p.pipe_type)) {
                // KG's laying lengths count otherwise (to where the next
                // socket begins): not checked yet
                if !t.z_spigot_out_of_socket && !v.iter().any(|x| x.id == t.id) {
                    v.push(t);
                }
            }
        }
        v
    };
    let mut seen: Vec<(usize, usize)> = vec![];
    for (k, n) in dn.iter().enumerate() {
        for (i, a) in n.arms.iter().enumerate() {
            // along the arm to the next node with fittings, through
            // straight joints of pipes without any
            let (mut pos, mut dir, mut pipe) = (n.pos, a.dir, a.pipe);
            let mut walked = 0.0;
            let mut hit: Option<(usize, usize)> = None;
            for _ in 0..50 {
                let Some(p) = pipe_of(pipe) else { break };
                let (s, e) = ends(model, p);
                let len = s.distance(e);
                if len < 1e-6 {
                    break;
                }
                let u = (e - s) / len;
                let here = (pos - s).dot(u);
                let way = if dir.dot(u) > 0.0 { 1.0 } else { -1.0 };
                // the nearest node of fittings on this pipe that way
                let mut best: Option<(f64, usize, usize)> = None;
                for (k2, m) in dn.iter().enumerate() {
                    if k2 == k && walked < 1e-9 {
                        continue;
                    }
                    for (j, b) in m.arms.iter().enumerate() {
                        if b.pipe != pipe || b.dir.dot(dir) > -0.99 {
                            continue;
                        }
                        let d = ((m.pos - s).dot(u) - here) * way;
                        if d > 1e-4 && best.is_none_or(|x| d < x.0) {
                            best = Some((d, k2, j));
                        }
                    }
                }
                if let Some((d, k2, j)) = best {
                    walked += d;
                    hit = Some((k2, j));
                    break;
                }
                // on to the pipe's end, and through a plain straight joint
                let end = if way > 0.0 { e } else { s };
                walked += (end - pos).length();
                if at_key.contains_key(&key(end)) {
                    break;
                }
                let Some((_, list)) = all.get(&key(end)) else {
                    break;
                };
                let [x, y] = list.as_slice() else { break };
                let next = if x.id == pipe { y } else { x };
                if next.id == pipe || next.dir.dot(dir) < 0.999 {
                    break;
                }
                (pos, dir, pipe) = (end, next.dir, next.id);
            }
            let Some((k2, j)) = hit else { continue };
            let pair = (k.min(k2), k.max(k2));
            if seen.contains(&pair) {
                continue;
            }
            seen.push(pair);
            let m = &dn[k2];
            let (Some(ra), Some(rb)) = (reach(n, i, &types_at(n)), reach(m, j, &types_at(m)))
            else {
                continue;
            };
            let need = ra + rb;
            if walked + 0.002 >= need {
                continue;
            }
            let short = need - walked;
            let (from, to, whole) = lengthened(n, i, m, j, short).unwrap_or((n.pos, n.pos, None));
            out.push(DrainCheck::Short {
                pipe: a.pipe,
                at: (n.pos + m.pos) / 2.0,
                len: walked,
                need,
                from,
                to,
                whole,
            });
        }
    }
    out
}

/// What a drain's junctions want put right (George 2026-12-10: "treba
/// popozerat vsetky mozne odbocky a napojenia").
#[derive(Clone, Debug, PartialEq)]
pub enum DrainCheck {
    /// A device's drain hose (a heat pump's condensate and safety valve
    /// outlet Ø25, a boiler's condensate DN20) straight on a drain pipe:
    /// it runs out free into a drip funnel with a trap (HL21: "kondenzát z
    /// klimatizácií a tepelných čerpadiel, poistné ventily ohrievačov;
    /// voľný výtok"), the pipe on from the funnel's DN32. The funnel goes
    /// on the pipe's end `t` (0 its start, 1 its end).
    Funnel {
        pipe: ElementId,
        t: f64,
        at: DVec3,
        outlet: f64,
    },
    /// A fixture's outlet wider than the pipe it goes into.
    Narrow {
        pipe: ElementId,
        at: DVec3,
        outlet: f64,
        pipe_d: f64,
    },
    /// A junction the maker has no piece for (two branches at one point
    /// neither across nor at a right angle, five pipes at one point): the
    /// branches at different heights.
    NoPiece {
        pipe: ElementId,
        at: DVec3,
        label: String,
    },
    /// A piece of pipe between two fittings shorter than their laying
    /// lengths (George 2026-12-10: "kontroluj najkratsi kus a treba to
    /// korigovat"): `len` drawn from node to node, `need` the two pieces'
    /// laying lengths, m. The fix moves the node `from` → `to` (a
    /// stack's lower branch down, a lying run's downstream fitting on
    /// along it), or with `whole` that pipe whole by `to` − `from` (the
    /// pipe a lying corner leaves by, moved off sideways), the pipes
    /// joined following and keeping their falls; `from` = `to` where
    /// neither keeps the fittings.
    Short {
        pipe: ElementId,
        at: DVec3,
        len: f64,
        need: f64,
        from: DVec3,
        to: DVec3,
        whole: Option<ElementId>,
    },
    /// A short upright piece of drain standing on a junction with its
    /// other end free (`len` m, `at` the junction): a vertical piece left
    /// when heights were moved (George 2026-12-10: "preco je tu akoby
    /// stupacka"). It is to be deleted.
    Stray {
        pipe: ElementId,
        at: DVec3,
        len: f64,
    },
    /// A fixture no foul drain pipe takes the waste of (George 2026-12-10:
    /// "vsetky spotrebice odkontroluj cez co sa napajaju na kanalizaciu"):
    /// no pipe's end at its waste connection, as the drainage calculation
    /// finds them; a dishwasher by a sink drains into the sink's trap
    /// ([`crate::fixturespec::sink_of`]) and is not one.
    Unconnected { object: ElementId, at: DVec3 },
    /// Two upright pieces of a stack one over the other in the same
    /// place, a little apart (George 2026-12-11: the upper part with its
    /// vent out over the roof 39 mm over the lower one's top, so neither
    /// the calculation nor the drawings took it): `pipe`'s free end
    /// (its start where `start`) at `from` belongs at `to`. The
    /// calculation takes them as joined (see
    /// [`crate::model::STACK_GAP`]); the fix moves the end there.
    Gap {
        pipe: ElementId,
        start: bool,
        from: DVec3,
        to: DVec3,
    },
}

impl DrainCheck {
    /// The pipe it is on; the fixture, for [`DrainCheck::Unconnected`].
    pub fn pipe(&self) -> ElementId {
        match self {
            DrainCheck::Funnel { pipe, .. }
            | DrainCheck::Narrow { pipe, .. }
            | DrainCheck::NoPiece { pipe, .. }
            | DrainCheck::Short { pipe, .. }
            | DrainCheck::Stray { pipe, .. }
            | DrainCheck::Gap { pipe, .. } => *pipe,
            DrainCheck::Unconnected { object, .. } => *object,
        }
    }
}

/// The fixtures no foul drain pipe takes the waste of (see
/// [`DrainCheck::Unconnected`]).
pub fn unconnected(model: &Model) -> Vec<DrainCheck> {
    let ends: Vec<DVec3> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.kind() == SystemKind::Sanitary => Some(ends(model, p)),
            _ => None,
        })
        .flat_map(|(a, b)| [a, b])
        .collect();
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        let Some(family) = creabim_core::fixture::family_of(model, e) else {
            continue;
        };
        if !crate::fixturespec::needs_drain(family)
            || crate::fixturespec::sink_of(model, e).is_some()
        {
            continue;
        }
        let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
        for c in creabim_core::fixture::connectors(model, e) {
            if c.kind != creabim_core::fixture::ConnKind::K {
                continue;
            }
            let at = c.at + DVec3::Z * floor;
            if !ends.iter().any(|q| q.distance(at) <= crate::model::REACH) {
                out.push(DrainCheck::Unconnected { object: e.id, at });
            }
        }
    }
    out
}

/// How short an upright drain piece standing free on a junction is taken
/// as left over, m ([`DrainCheck::Stray`]): about the laying lengths of
/// the fittings it would take (AS+ manual 2019 pp. 24–26), so none fits
/// on it; a riser to a fixture or a stack is longer.
const STRAY: f64 = 0.1;

/// The drains' junctions to put right (see [`DrainCheck`]).
pub fn drain_checks(model: &Model) -> Vec<DrainCheck> {
    let mut out = vec![];
    let free = free_ends(model);
    let funnels: Vec<DVec3> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(v) if v.kind == "kondenzat" => {
                match model.get(v.pipe).map(|h| &h.kind) {
                    Some(ElementKind::Pipe(p)) => {
                        let z = model.level(p.level).map_or(0.0, |l| l.elevation);
                        Some(v.at(p) + DVec3::Z * z)
                    }
                    _ => None,
                }
            }
            _ => None,
        })
        .collect();
    let all = nodes(model);
    for (pos, list) in all.values() {
        let (pos, list) = (*pos, list.as_slice());
        match list {
            [x] if is_drain(x.pipe.kind()) => {
                let near = |q: &DVec3| {
                    q.truncate().distance(pos.truncate()) < 0.05 && (q.z - pos.z).abs() < 0.3
                };
                // a short upright piece standing free on a junction: left
                // over (George 2026-12-10, "akoby stupacka")
                let (a, b) = ends(model, x.pipe);
                let other = if key(a) == key(pos) { b } else { a };
                if x.len < STRAY
                    && a.truncate().distance(b.truncate()) < 1e-6
                    && all.get(&key(other)).is_some_and(|(_, l)| l.len() >= 3)
                    && !free.connections.iter().any(|q| q.distance(pos) < 0.05)
                    && !free.valves.iter().any(|q| q.distance(pos) < 0.05)
                    && !free.outlets.iter().any(|o| near(&o.at))
                {
                    out.push(DrainCheck::Stray {
                        pipe: x.id,
                        at: other,
                        len: x.len,
                    });
                    continue;
                }
                if !free.outlets.iter().any(|o| !o.funnel && near(&o.at)) {
                    continue;
                }
                let Some(d) = outlet_at(model, &free, pos, x.pipe.outer_mm) else {
                    continue;
                };
                if funnels.iter().any(near) {
                    continue;
                }
                let (a, _) = ends(model, x.pipe);
                if d < 31.5 {
                    out.push(DrainCheck::Funnel {
                        pipe: x.id,
                        t: if key(a) == key(pos) { 0.0 } else { 1.0 },
                        at: pos,
                        outlet: d,
                    });
                } else if d > x.pipe.outer_mm + 0.6 {
                    out.push(DrainCheck::Narrow {
                        pipe: x.id,
                        at: pos,
                        outlet: d,
                        pipe_d: x.pipe.outer_mm,
                    });
                }
            }
            _ if list.len() >= 3 && list.iter().all(|x| is_drain(x.pipe.kind())) => {
                if list.len() > 4 {
                    out.push(DrainCheck::NoPiece {
                        pipe: list[0].id,
                        at: pos,
                        label: format!("{} {}", list.len(), "potrubí v jednom bode"),
                    });
                    continue;
                }
                // a make without a catalogue (generic PP-HT) has no pieces
                // to choose from
                let listed = list.iter().all(|x| {
                    pipe_types::by_id(&x.pipe.pipe_type)
                        .is_some_and(|t| t.fittings.iter().any(|f| f.kind == "Tee"))
                });
                if !listed || !drain_node(list) {
                    continue;
                }
                if let Some(p) = drain_parts(list, out_arm(list))
                    .into_iter()
                    .find(|p| p.kind == FittingKind::Branch && p.code.is_empty())
                {
                    out.push(DrainCheck::NoPiece {
                        pipe: list[0].id,
                        at: pos,
                        label: p.label,
                    });
                }
            }
            _ => {}
        }
    }
    out.extend(short_pieces(model));
    out.extend(unconnected(model));
    // the stacks' pieces not snapped together, each drain system's
    let mut codes: Vec<&str> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if is_drain(p.kind()) => Some(p.system.as_str()),
            _ => None,
        })
        .collect();
    codes.sort_unstable();
    codes.dedup();
    for code in codes {
        out.extend(
            crate::model::stack_gaps(model, code)
                .into_iter()
                .map(|g| DrainCheck::Gap {
                    pipe: g.pipe,
                    start: g.start,
                    from: g.from,
                    to: g.to,
                }),
        );
    }
    // a junction with a piece left over on it is told by that piece
    let strays: Vec<[i64; 3]> = out
        .iter()
        .filter_map(|c| match c {
            DrainCheck::Stray { at, .. } => Some(key(*at)),
            _ => None,
        })
        .collect();
    out.retain(|c| !matches!(c, DrainCheck::NoPiece { at, .. } if strays.contains(&key(*at))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Element, Level, Transaction};

    /// A pipe: its system, type, size and ends.
    type Run<'a> = (&'a str, &'a str, f64, [f64; 3], [f64; 3]);

    fn model(pipes: &[Run]) -> Model {
        let mut m = Model::new();
        let l = Element::new(
            "Ground",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = l.id;
        let mut tx = Transaction::new("pipes").insert(l);
        for (system, kind, nominal, a, b) in pipes {
            let t = pipe_types::by_id(kind).unwrap();
            let s = t.size(*nominal).unwrap();
            tx = tx.insert(Element::new(
                "Pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: system.to_string(),
                    start: DVec3::from_array(*a),
                    end: DVec3::from_array(*b),
                    pipe_type: kind.to_string(),
                    nominal_mm: *nominal,
                    outer_mm: s.outer_mm,
                    inner_mm: s.inner_mm,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            ));
        }
        tx.apply(&mut m).unwrap();
        m
    }

    #[test]
    fn every_pipe_going_on_smaller_is_marked_runs_and_branches() {
        // HERZ 32 on as 25: a reducer, its triangle pointing into the 25
        let m = model(&[
            ("SV", "HERZ", 32.0, [0.0, 0.0, 0.3], [2.0, 0.0, 0.3]),
            ("SV", "HERZ", 25.0, [2.0, 0.0, 0.3], [4.0, 0.0, 0.3]),
        ]);
        let r = run_reductions(&m);
        assert_eq!(r.len(), 1);
        assert!((r[0].dir.x - 1.0).abs() < 1e-9 && r[0].d_small < r[0].d_big);
        // a tee: 32 in, 25 on, 16 off to the side: both smaller pipes
        // marked, the run's reducer counted
        let m = model(&[
            ("SV", "HERZ", 32.0, [0.0, 0.0, 0.3], [2.0, 0.0, 0.3]),
            ("SV", "HERZ", 25.0, [2.0, 0.0, 0.3], [4.0, 0.0, 0.3]),
            ("SV", "HERZ", 16.0, [2.0, 0.0, 0.3], [2.0, 2.0, 0.3]),
        ]);
        let r = run_reductions(&m);
        assert_eq!(r.len(), 2);
        assert!(r.iter().any(|r| (r.dir.x - 1.0).abs() < 1e-9));
        assert!(r
            .iter()
            .any(|r| (r.dir.y - 1.0).abs() < 1e-9 && r.d_small < 17.0));
        let f = derive(&m);
        assert!(f.iter().any(|f| f.kind == FittingKind::Tee));
        assert!(f.iter().any(|f| f.kind == FittingKind::Reducer));
        // a 32 teed into the middle of a 25 running past (not split
        // there), as in George's corridor: marked after the tee, on both
        // ways of the 25 (George 2026-12-02)
        let m = model(&[
            ("SV", "HERZ", 25.0, [2.0, -2.0, 0.3], [2.0, 2.0, 0.3]),
            ("SV", "HERZ", 32.0, [0.0, 0.0, 0.3], [1.998, 0.0, 0.3]),
        ]);
        let r = run_reductions(&m);
        assert_eq!(r.len(), 2, "{r:?}");
        assert!(r
            .iter()
            .all(|r| r.tee && r.dir.x.abs() < 1e-6 && r.d_small < r.d_big));
        // drains are not marked
        let m = model(&[
            ("K", "PPHT", 110.0, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            ("K", "PPHT", 75.0, [2.0, 0.0, 0.0], [4.0, 0.0, 0.0]),
        ]);
        assert!(run_reductions(&m).is_empty());
    }

    #[test]
    fn a_corner_is_an_elbow_unless_the_pipe_is_bent() {
        // drainage at a right angle: an 87° elbow
        let m = model(&[
            ("K", "PPHT", 100.0, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            ("K", "PPHT", 100.0, [2.0, 0.0, 0.0], [2.0, 2.0, 0.0]),
        ]);
        let f = derive(&m);
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].kind, f[0].angle), (FittingKind::Elbow, Some(87.0)));
        assert!(f[0].label.starts_with("Koleno 87°"), "{}", f[0].label);
        // multilayer pipe 16: bent, no fitting
        let m = model(&[
            ("SV", "HERZ", 16.0, [0.0, 0.0, 0.3], [2.0, 0.0, 0.3]),
            ("SV", "HERZ", 16.0, [2.0, 0.0, 0.3], [2.0, 2.0, 0.3]),
        ]);
        assert!(derive(&m).is_empty());
        // 32: too large to bend, the maker's elbow with its code
        let m = model(&[
            ("SV", "HERZ", 32.0, [0.0, 0.0, 0.3], [2.0, 0.0, 0.3]),
            ("SV", "HERZ", 32.0, [2.0, 0.0, 0.3], [2.0, 2.0, 0.3]),
        ]);
        let f = derive(&m);
        assert_eq!(f[0].kind, FittingKind::Elbow);
        assert!(
            f[0].label.contains("HERZ") && !f[0].code.is_empty(),
            "{:?}",
            f[0]
        );
    }

    #[test]
    fn a_wavin_kg_sewer_takes_wavins_fittings_by_code() {
        // George 2026-12-04: "používam Wavin"; codes from Wavin's KG
        // catalogue pp. 181-185
        let m = model(&[
            ("K", "KG", 150.0, [0.0, 0.0, -1.0], [2.0, 0.0, -1.0]),
            ("K", "KG", 100.0, [2.0, 0.0, -1.0], [4.0, 0.0, -1.0]),
        ]);
        let f = derive(&m);
        assert_eq!((f.len(), f[0].code.as_str()), (1, "SF720200W"), "{f:?}");
        assert_eq!(f[0].label, "Wavin KG Redukcia KGR d160/110");
        let m = model(&[
            ("K", "KG", 100.0, [0.0, 0.0, -1.0], [2.0, 0.0, -1.0]),
            ("K", "KG", 100.0, [2.0, 0.0, -1.0], [2.0, 2.0, -1.0]),
        ]);
        assert_eq!(derive(&m)[0].code, "SF650400W");
        let m = model(&[
            ("K", "KG", 150.0, [0.0, 0.0, -1.0], [2.0, 0.0, -1.0]),
            ("K", "KG", 150.0, [2.0, 0.0, -1.0], [4.0, 0.0, -1.0]),
            ("K", "KG", 100.0, [2.0, 0.0, -1.0], [3.0, 1.0, -1.0]),
        ]);
        let f = derive(&m);
        assert_eq!((f[0].code.as_str(), f[0].angle), ("SF662000W", Some(45.0)));
    }

    #[test]
    fn the_service_pipe_meets_the_house_pipe_by_two_adaptors() {
        // PE 100 D32 in from the meter shaft, HERZ PipeFix 32 x 3 on
        let m = model(&[
            ("SV", "PE100V", 32.0, [0.0, 0.0, -1.0], [2.0, 0.0, -1.0]),
            ("SV", "HERZ", 32.0, [2.0, 0.0, -1.0], [3.0, 0.0, -1.0]),
        ]);
        let f = derive(&m);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, FittingKind::Transition);
        assert_eq!(f[0].code, "7030023 + 1 7032 13", "{}", f[0].label);
        assert!(f[0].label.contains("Plasson 7030") && f[0].label.contains("HERZ PipeFix"));
        // to 26 x 3 by the same thread 1"
        let m = model(&[
            ("SV", "PE100V", 32.0, [0.0, 0.0, -1.0], [2.0, 0.0, -1.0]),
            ("SV", "HERZ", 26.0, [2.0, 0.0, -1.0], [3.0, 0.0, -1.0]),
        ]);
        assert_eq!(derive(&m)[0].code, "7030023 + 1 7026 13");
        // PE 100 bends at 20 x D: a long sweep, no elbow
        let m = model(&[
            ("SV", "PE100V", 32.0, [0.0, 0.0, -1.0], [3.0, 0.0, -1.0]),
            ("SV", "PE100V", 32.0, [3.0, 0.0, -1.0], [3.0, 3.0, -1.0]),
        ]);
        assert!(derive(&m).is_empty());
    }

    #[test]
    fn three_pipes_are_a_tee_or_a_branch_and_sizes_reduce() {
        let m = model(&[
            ("K", "PPHT", 100.0, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            ("K", "PPHT", 100.0, [2.0, 0.0, 0.0], [4.0, 0.0, 0.0]),
            ("K", "PPHT", 50.0, [2.0, 0.0, 0.0], [3.0, 1.0, 0.0]),
        ]);
        let f = derive(&m);
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].kind, f[0].angle), (FittingKind::Branch, Some(45.0)));
        assert_eq!(f[0].label, "Odbočka 45° PP-HT 110/50", "{}", f[0].label);
        // the branch narrows at the node
        // insulation: heat insulation on hot water, against condensation
        // on cold, none on drainage; typed 0 keeps a pipe bare
        let ins = insulation(&m, 5.0);
        assert!(ins.iter().all(|l| l.system != "K" && l.mm > 0.0));
        let r = reductions(&m);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].d_big, r[0].d_small), (110.0, 50.0));
        let ElementKind::Pipe(small) = &m.get(r[0].pipe).unwrap().kind else {
            panic!()
        };
        assert_eq!(reductions_of(&m, small), [Some(110.0), None]);
        // counted for the schedule
        let s = summary(&f);
        assert_eq!((s.len(), s[0].count), (1, 1));
    }

    #[test]
    fn a_branch_joined_to_the_middle_of_a_pipe_is_a_branch_too() {
        let m = model(&[
            ("K", "PPHT", 100.0, [0.0, 0.0, 0.0], [4.0, 0.0, 0.0]),
            ("K", "PPHT", 50.0, [2.0, 0.0, 0.0], [3.0, 1.0, 0.0]),
        ]);
        let f = derive(&m);
        assert_eq!(f.len(), 1);
        assert_eq!((f[0].kind, f[0].angle), (FittingKind::Branch, Some(45.0)));
        assert_eq!(f[0].pipes.len(), 3, "the main counted on both sides");
    }

    /// Fittings chosen by hand (George 2026-12-21) are what the schedule
    /// and the drain plan have there, until they follow the pipes again.
    #[test]
    fn fittings_chosen_by_hand_take_the_place_of_those_found() {
        use creabim_core::mep::OwnJoint;
        let mut m = model(&[
            ("K", "WAS", 100.0, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            ("K", "WAS", 100.0, [2.0, 0.0, 0.0], [2.0, 2.0, 0.0]),
        ]);
        let ids: Vec<ElementId> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Pipe(_)))
            .map(|e| e.id)
            .collect();
        // each pipe meets the other at one of its ends only
        let at = |m: &Model, id| [false, true].map(|end| joint(m, id, end));
        let found = at(&m, ids[0]).into_iter().flatten().next().unwrap();
        assert_eq!(found.own, None);
        assert_eq!(found.parts[0].code, "HF015350W");
        let end = at(&m, ids[0])[1].is_some();
        assert!(at(&m, ids[0])[usize::from(!end)].is_none());
        // two 45° elbows instead of the 87° one, from the maker's list
        let half = choices(&m, ids[0], end)
            .into_iter()
            .find(|f| f.kind == FittingKind::Elbow && f.angle == Some(45.0))
            .unwrap();
        assert!(!half.code.is_empty());
        let e = m.get(ids[0]).unwrap().clone();
        let mut own = e.clone();
        if let ElementKind::Pipe(p) = &mut own.kind {
            p.fits = vec![OwnJoint {
                end,
                parts: vec![half.clone(), half.clone()],
            }];
        }
        Transaction::new("own")
            .replace(e, own)
            .apply(&mut m)
            .unwrap();
        let f = derive(&m);
        assert_eq!(f.len(), 2, "{f:?}");
        assert!(f.iter().all(|f| f.code == half.code));
        let n = drain_nodes(&m);
        assert_eq!(n[0].parts.len(), 2);
        assert!(n[0].parts.iter().all(|p| p.mark == "45°"), "{:?}", n[0]);
        // seen from the other pipe too
        let seen = at(&m, ids[1]).into_iter().flatten().next().unwrap();
        assert_eq!(seen.own, Some((ids[0], end)));
        creabim_core::detach::rejoin(&m, &[ids[0]])
            .unwrap()
            .apply(&mut m)
            .unwrap();
        assert_eq!(derive(&m)[0].code, "HF015350W");
    }

    #[test]
    fn wavin_drainage_takes_its_makers_elbows_and_branches_with_codes() {
        let m = model(&[
            ("K", "WAS", 100.0, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            ("K", "WAS", 100.0, [2.0, 0.0, 0.0], [2.0, 2.0, 0.0]),
        ]);
        let f = derive(&m);
        assert_eq!(f[0].code, "HF015350W", "{:?}", f[0]);
        assert!(
            f[0].label.contains("Wavin AS+ Koleno 87°"),
            "{}",
            f[0].label
        );
        let m = model(&[
            ("K", "WSI", 100.0, [0.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
            ("K", "WSI", 100.0, [2.0, 0.0, 0.0], [4.0, 0.0, 0.0]),
            ("K", "WSI", 50.0, [2.0, 0.0, 0.0], [3.0, 1.0, 0.0]),
        ]);
        let f = derive(&m);
        assert_eq!(f[0].kind, FittingKind::Branch);
        assert!(
            f[0].label.starts_with("Wavin SiTech+ Odbočka 45°"),
            "{}",
            f[0].label
        );
        assert!(!f[0].code.is_empty());
    }

    #[test]
    fn two_sizes_in_line_are_a_reducer() {
        let m = model(&[
            ("SV", "PPR", 25.0, [0.0, 0.0, 0.3], [2.0, 0.0, 0.3]),
            ("SV", "PPR", 20.0, [2.0, 0.0, 0.3], [4.0, 0.0, 0.3]),
        ]);
        let f = derive(&m);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].kind, FittingKind::Reducer);
    }
    #[test]
    fn drain_fittings_are_put_together_from_the_makers_pieces() {
        // the nodes where pipes meet (the free upper ends take plugs)
        let drain_nodes = |m: &Model| -> Vec<DrainNode> {
            drain_nodes(m)
                .into_iter()
                .filter(|n| n.arms.len() > 1)
                .collect()
        };
        // George's sample: a D125 run going on as D160 with a D125 branch
        // at 45°. Wavin KG has the 160/125 branch: R125/160 + O160/125.
        let pipes = |t: &str| {
            model(&[
                ("K", t, 125.0, [0.0, 3.0, 0.06], [0.0, 0.0, 0.0]),
                ("K", t, 150.0, [0.0, 0.0, 0.0], [0.0, -3.0, -0.06]),
                ("K", t, 125.0, [-2.0, 2.0, 0.06], [0.0, 0.0, 0.0]),
            ])
        };
        let m = pipes("KG");
        let n = drain_nodes(&m);
        assert_eq!(n.len(), 1);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["R125/160", "O160/125"]);
        assert!(
            n[0].parts.iter().all(|p| !p.code.is_empty()),
            "{:?}",
            n[0].parts
        );
        // the water leaves by the D160
        assert!(n[0].arms.iter().any(|a| a.out && a.outer > 150.0));
        // SiTech+ makes no 160/125 branch: the 160/160 one and a reducer
        // on the branch too, each by Wavin's code
        let m = pipes("WSI");
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["R125/160", "R125/160", "O160/160"]);
        let f = derive(&m);
        // and a plug on each free upper end
        assert_eq!(f.len(), 5, "{f:?}");
        assert!(f.iter().all(|f| f.code.starts_with("HF2")), "{f:?}");
        assert_eq!(f.iter().filter(|f| f.kind == FittingKind::Plug).count(), 2);
        assert!(f.iter().any(|f| f.label == "Wavin SiTech+ Zátka d125"));
        // a D110 square into a D160 KG lying run: the 45° branch and a 45°
        // elbow on the branch pipe (George 2026-12-09: "odbočky treba
        // riešiť viac 45°")
        let m = model(&[
            ("K", "KG", 150.0, [0.0, 3.0, 0.06], [0.0, 0.0, 0.0]),
            ("K", "KG", 150.0, [0.0, 0.0, 0.0], [0.0, -3.0, -0.06]),
            ("K", "KG", 100.0, [3.0, 0.0, 0.06], [0.0, 0.0, 0.0]),
        ]);
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["O160/110", "45°"]);
        assert_eq!(n[0].parts[0].angle, Some(45.0));
        assert_eq!(n[0].parts[1].code, "SF650200W");
        // drawn at 45° from upstream: the branch alone
        let m = model(&[
            ("K", "KG", 150.0, [0.0, 3.0, 0.06], [0.0, 0.0, 0.0]),
            ("K", "KG", 150.0, [0.0, 0.0, 0.0], [0.0, -3.0, -0.06]),
            ("K", "KG", 100.0, [2.0, 2.0, 0.06], [0.0, 0.0, 0.0]),
        ]);
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["O160/110"]);
        // a branch into a stack: the drawn (square) one, as the drainage
        // settings choose the stack's fittings
        let m = model(&[
            ("K", "KG", 100.0, [0.0, 0.0, 3.0], [0.0, 0.0, 0.0]),
            ("K", "KG", 100.0, [0.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
            ("K", "KG", 100.0, [2.0, 0.0, 0.04], [0.0, 0.0, 0.0]),
        ]);
        let n = drain_nodes(&m);
        assert_eq!(n[0].parts[0].angle, Some(87.0), "{:?}", n[0].parts);
        // a stack's foot: two 45° elbows, not one of 87° (Sokol,
        // Peráčková 2023: over 45° the water jumps; Wavin AS+ manual)
        let m = model(&[
            ("K", "KG", 100.0, [0.0, 0.0, 3.0], [0.0, 0.0, 0.0]),
            ("K", "KG", 100.0, [0.0, 0.0, 0.0], [3.0, 0.0, -0.06]),
        ]);
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["45°", "45°"]);
        assert!(n[0].parts.iter().all(|p| p.code == "SF650200W"));
        // ... unless a pipe there is set against it: one elbow (George
        // 2026-12-10: "2×45° daj na výber ... aj vo zvislom smere")
        let set = |m: &mut Model, to: bool| {
            let ids: Vec<_> = m.iter().map(|e| e.id).collect();
            let was = m.get(ids[1]).unwrap().clone();
            let mut e = was.clone();
            if let ElementKind::Pipe(p) = &mut e.kind {
                p.turn45 = Some(to);
            }
            Transaction::new("turn").replace(was, e).apply(m).unwrap();
        };
        let mut m2 = m.clone();
        set(&mut m2, false);
        let n = drain_nodes(&m2);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["87°"]);
        // a lying square corner: one 87° elbow by the rule, two 45° ones
        // where a pipe is set to it
        let mut m = model(&[
            ("K", "KG", 100.0, [0.0, 3.0, 0.06], [0.0, 0.0, 0.0]),
            ("K", "KG", 100.0, [0.0, 0.0, 0.0], [3.0, 0.0, -0.06]),
        ]);
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["87°"]);
        set(&mut m, true);
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["45°", "45°"]);
        // a D110 turning by 60°: no such elbow, a 15° and a 45° one
        let m = model(&[
            ("K", "WSI", 100.0, [0.0, 3.0, 0.06], [0.0, 0.0, 0.0]),
            ("K", "WSI", 100.0, [0.0, 0.0, 0.0], [2.598, -1.5, -0.06]),
        ]);
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["15°", "45°"]);
        // D50 and smaller: no marks in the plan (still in the take-off)
        let m = model(&[
            ("K", "WSI", 50.0, [0.0, 3.0, 0.06], [0.0, 0.0, 0.0]),
            ("K", "WSI", 40.0, [0.0, 0.0, 0.0], [0.0, -3.0, -0.06]),
        ]);
        assert!(drain_nodes(&m).is_empty());
        assert!(derive(&m).iter().any(|f| f.kind == FittingKind::Reducer));
    }

    #[test]
    fn an_as_plus_stack_goes_into_kg_in_the_ground_by_a_reducer_and_kg_elbows() {
        // George 2026-12-10: an AS+ DN75 stack, KG 110 on from its foot
        // in the ground: the AS+ reducer 110/75 into the KG socket (Wavin:
        // HT into KG "lze provést přímo"), the turn in KG 2 × 45°
        let m = model(&[
            ("K", "WAS", 70.0, [0.0, 0.0, 0.6], [0.0, 0.0, -0.6]),
            ("K", "KG", 100.0, [0.0, 0.0, -0.6], [3.0, 0.0, -0.66]),
        ]);
        let f = derive(&m);
        let codes: Vec<&str> = f.iter().map(|f| f.code.as_str()).collect();
        assert_eq!(codes, ["HF017040W", "SF650200W", "SF650200W"], "{f:?}");
        assert!(f.iter().all(|f| f.kind != FittingKind::Transition), "{f:?}");
        let n = drain_nodes(&m);
        let marks: Vec<&str> = n[0].parts.iter().map(|p| p.mark.as_str()).collect();
        assert_eq!(marks, ["R75/110", "45°", "45°"]);
        // the 75 widens to the 110 at its foot (the reducer in 3D)
        let was = m
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.pipe_type == "WAS" => Some(p.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(reductions_of(&m, &was), [None, Some(110.0)]);
        // water pipes of two makes still meet by a transition
        let m = model(&[
            ("SV", "HERZ", 32.0, [0.0, 0.0, 0.3], [2.0, 0.0, 0.3]),
            ("SV", "PPR", 32.0, [2.0, 0.0, 0.3], [4.0, 0.0, 0.3]),
        ]);
        assert_eq!(derive(&m)[0].kind, FittingKind::Transition);
    }

    #[test]
    fn every_drain_junction_is_put_together_from_real_pieces() {
        // George 2026-12-10: "treba popozerat vsetky mozne odbocky a
        // napojenia a korektne realne doplnat tvarovky"
        let codes = |m: &Model| {
            // the free ends' plugs aside
            let mut c: Vec<String> = derive(m)
                .into_iter()
                .filter(|f| f.kind != FittingKind::Plug)
                .map(|f| f.code)
                .collect();
            c.sort();
            c
        };
        // a WC into an AS+ stack at 87°: AS+ "Odbočka 87°" 110/110
        // (wavin.com/cz HF016290W), not a 45° one and an elbow
        let m = model(&[
            ("K", "WAS", 100.0, [0.0, 0.0, 2.0], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.5], [0.0, 0.0, -0.5]),
            ("K", "WAS", 100.0, [1.0, 0.0, 0.52], [0.0, 0.0, 0.5]),
        ]);
        assert!(
            codes(&m).contains(&"HF016290W".to_string()),
            "{:?}",
            derive(&m)
        );
        // an AS+ branch into a KG run in the ground: KG's own 45° branch,
        // the AS+ reducer 110/50 in its socket, an AS+ 45° elbow
        let m = model(&[
            ("K", "KG", 100.0, [0.0, 0.0, -0.50], [1.5, 0.0, -0.53]),
            ("K", "KG", 100.0, [1.5, 0.0, -0.53], [3.0, 0.0, -0.56]),
            ("K", "WAS", 50.0, [1.5, 1.0, -0.51], [1.5, 0.0, -0.53]),
        ]);
        assert_eq!(
            codes(&m),
            ["HF015020W", "HF017030W", "SF660000W"],
            "{:?}",
            derive(&m)
        );
        // two WCs into a stack at one height: across each other a double
        // branch, at a right angle a corner one, else none the maker has
        let two = |bx: [f64; 3]| {
            model(&[
                ("K", "WAS", 100.0, [0.0, 0.0, 2.0], [0.0, 0.0, 0.5]),
                ("K", "WAS", 100.0, [0.0, 0.0, 0.5], [0.0, 0.0, -0.5]),
                ("K", "WAS", 100.0, [1.0, 0.0, 0.52], [0.0, 0.0, 0.5]),
                ("K", "WAS", 100.0, bx, [0.0, 0.0, 0.5]),
            ])
        };
        assert_eq!(codes(&two([-1.0, 0.0, 0.52])), ["HF016500W"]);
        assert_eq!(codes(&two([0.0, 1.0, 0.52])), ["HF016520W"]);
        // a branch up to 45° off across comes in by an elbow on it
        // (George 2026-12-11: his condensate D50 into K2 160° from the
        // WC branch): the double branch, the reducer 110/50, a 15° elbow
        let d50 = model(&[
            ("K", "WAS", 100.0, [0.0, 0.0, 2.0], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.5], [0.0, 0.0, -0.5]),
            ("K", "WAS", 100.0, [1.0, 0.0, 0.52], [0.0, 0.0, 0.5]),
            ("K", "WAS", 50.0, [-0.94, -0.34, 0.53], [0.0, 0.0, 0.5]),
        ]);
        let f = derive(&d50);
        assert!(codes(&d50).contains(&"HF016500W".to_string()), "{f:?}");
        assert!(
            f.iter().any(|f| f.label.contains("Redukcia d110/50")),
            "{f:?}"
        );
        assert!(
            f.iter().any(|f| f.label.contains("Koleno 15° d50")),
            "{f:?}"
        );
        // two branches 32° apart: no maker's piece
        let odd = two([0.85, 0.53, 0.52]);
        let f = derive(&odd);
        assert!(
            f.iter()
                .any(|f| f.code.is_empty() && f.label.contains("nemá")),
            "{f:?}"
        );
        let n = drain_nodes(&odd);
        assert!(
            n.iter()
                .any(|n| n.arms.len() == 4 && n.parts[0].mark == "O110/110/110"),
            "{n:?}"
        );
        // a washbasin's siphon 1½" into an AS+ D50: its connection piece
        // and seal; SiTech+ has the reducer 50/40; a device's DN25 hose
        // needs a funnel, the pipe the WC's size nothing
        let c = |t: &str, big: f64, d: f64| -> Vec<String> {
            outlet_parts(pipe_types::by_id(t), big, d, 0)
                .into_iter()
                .map(|p| p.code)
                .collect()
        };
        assert_eq!(c("WAS", 50.0, 40.0), ["HF017681W", "4024658"]);
        assert_eq!(c("WAS", 50.0, 32.0), ["HF017681W", "4024657"]);
        assert_eq!(c("WSI", 50.0, 40.0), ["HF220031W"]);
        assert!(c("WAS", 50.0, 25.0).is_empty());
        assert!(c("WAS", 110.0, outlet_d(100.0)).is_empty());
    }

    #[test]
    fn a_piece_shorter_than_its_fittings_is_told_and_put_right() {
        // George 2026-12-10: "kontroluj najkratsi kus a treba to
        // korigovat". Two branches 4 cm apart on an AS+ stack: the D50's
        // 87° branch 110/50 (its spigot 85 mm, AS+ manual 2019 p. 25) over
        // the WC's 87° 110/110 (its run socket 56 mm) need 141 mm
        let m = model(&[
            ("K", "WAS", 100.0, [0.0, 0.0, 2.0], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.5], [0.0, 0.0, 0.46]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.46], [0.0, 0.0, -0.5]),
            ("K", "WAS", 50.0, [-1.0, 0.0, 0.52], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [4.0, 0.0, 0.54], [0.0, 0.0, 0.46]),
        ]);
        let short: Vec<DrainCheck> = drain_checks(&m)
            .into_iter()
            .filter(|c| matches!(c, DrainCheck::Short { .. }))
            .collect();
        let [DrainCheck::Short {
            len,
            need,
            from,
            to,
            ..
        }] = short.as_slice()
        else {
            panic!("{short:?}");
        };
        assert!(
            (len - 0.04).abs() < 1e-6 && (need - 0.141).abs() < 1e-6,
            "{len} {need}"
        );
        // the WC's long branch at 2 % takes the lower branch 10 cm down
        // (4,5 %, 1,4° steeper: still the 87° branch)
        assert!(from.distance(DVec3::new(0.0, 0.0, 0.46)) < 1e-6, "{from}");
        assert!(
            to.distance(DVec3::new(0.0, 0.0, 0.46 - 0.101)) < 1e-6,
            "{to}"
        );
        // a short WC branch would turn steeper than its fitting: no fix,
        // the drawing changes (the D50 under the WC's branch)
        let m = model(&[
            ("K", "WAS", 100.0, [0.0, 0.0, 2.0], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.5], [0.0, 0.0, 0.46]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.46], [0.0, 0.0, -0.5]),
            ("K", "WAS", 50.0, [-1.0, 0.0, 0.52], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [0.45, 0.0, 0.47], [0.0, 0.0, 0.46]),
        ]);
        let short: Vec<DrainCheck> = drain_checks(&m)
            .into_iter()
            .filter(|c| matches!(c, DrainCheck::Short { .. }))
            .collect();
        let [DrainCheck::Short { from, to, .. }] = short.as_slice() else {
            panic!("{short:?}");
        };
        assert_eq!(from, to);
        // two 87° elbows 5 cm apart on a lying AS+ 110: the lower elbow's
        // spigot 114 mm and the other's socket 61 mm; the downstream one on
        let m = model(&[
            ("K", "WAS", 100.0, [0.0, 1.0, 0.62], [0.0, 0.0, 0.6]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.6], [0.05, 0.0, 0.599]),
            ("K", "WAS", 100.0, [0.05, 0.0, 0.599], [0.05, -3.0, 0.539]),
        ]);
        let short: Vec<DrainCheck> = drain_checks(&m)
            .into_iter()
            .filter(|c| matches!(c, DrainCheck::Short { .. }))
            .collect();
        let [DrainCheck::Short {
            need,
            from,
            to,
            whole,
            ..
        }] = short.as_slice()
        else {
            panic!("{short:?}");
        };
        assert!(*need > 0.1, "{need}");
        assert!(from.distance(DVec3::new(0.05, 0.0, 0.599)) < 1e-6, "{from}");
        assert!(whole.is_some());
        assert!(to.x > 0.05 + 0.1, "{to}");
        // pieces long enough are not told
        let m = model(&[
            ("K", "WAS", 100.0, [0.0, 0.0, 2.0], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.5], [0.0, 0.0, 0.3]),
            ("K", "WAS", 100.0, [0.0, 0.0, 0.3], [0.0, 0.0, -0.5]),
            ("K", "WAS", 50.0, [-1.0, 0.0, 0.52], [0.0, 0.0, 0.5]),
            ("K", "WAS", 100.0, [4.0, 0.0, 0.38], [0.0, 0.0, 0.3]),
        ]);
        assert!(!drain_checks(&m)
            .iter()
            .any(|c| matches!(c, DrainCheck::Short { .. })));
    }

    #[test]
    fn every_fixture_drains_through_its_trap_or_is_told() {
        let mut m = model(&[]);
        let level = m.levels().next().unwrap().0.id;
        let mut ids = vec![];
        for (key, x) in [
            ("starter/sink-unit-1000", 0.0),
            ("starter/pd-umyvacka-riadu", 1.0),
            ("starter/pd-pracka", 5.0),
            ("starter/washbasin", 8.0),
        ] {
            let o = creabim_core::catalogue::starter(key).unwrap();
            let (tx, id) =
                creabim_core::objects::place(&m, &o, level, glam::DVec2::new(x, 0.0), 0.0);
            tx.apply(&mut m).unwrap();
            ids.push(id);
        }
        let waste = |m: &Model, id| {
            creabim_core::fixture::connectors(m, m.get(id).unwrap())
                .into_iter()
                .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
                .unwrap()
                .at
        };
        // the basin's waste into an AS+ D50
        let b = waste(&m, ids[3]);
        let t = pipe_types::by_id("WAS").unwrap();
        let z = t.size(50.0).unwrap();
        let pipe = Element::new(
            "Pipe",
            ElementKind::Pipe(Pipe {
                level,
                system: "K".into(),
                start: b,
                end: b + DVec3::new(0.0, 1.0, -0.02),
                pipe_type: "WAS".into(),
                nominal_mm: 50.0,
                outer_mm: z.outer_mm,
                inner_mm: z.inner_mm,
                height_mm: None,
                insulation_mm: 0.0,
                insulation_set: false,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        );
        Transaction::new("waste")
            .insert(pipe)
            .apply(&mut m)
            .unwrap();
        // HL 134/50 gives the D50 its own size: no connection piece
        assert_eq!(
            crate::fixturespec::outlet_of(&m, m.get(ids[3]).unwrap(), 50.0),
            Some(50.0)
        );
        assert!(
            derive(&m).iter().all(|f| !f.label.contains("Pripájací")),
            "{:?}",
            derive(&m)
        );
        // the sink and the washing machine have no pipe; the dishwasher
        // by the sink drains into its trap
        let open: Vec<ElementId> = unconnected(&m).iter().map(|c| c.pipe()).collect();
        assert_eq!(open, vec![ids[0], ids[2]]);
        let dish = m.get(ids[1]).unwrap();
        assert_eq!(crate::fixturespec::sink_of(&m, dish), Some(ids[0]));
        assert_eq!(crate::fixturespec::trap_item(&m, dish), None);
        assert!(crate::fixturespec::trap_item(&m, m.get(ids[2]).unwrap())
            .is_some_and(|t| t.contains("HL 404")));
        // away from the sink it wants a pipe of its own
        let o = creabim_core::catalogue::starter("starter/pd-umyvacka-riadu").unwrap();
        let (tx, far) =
            creabim_core::objects::place(&m, &o, level, glam::DVec2::new(3.5, 0.0), 0.0);
        tx.apply(&mut m).unwrap();
        assert!(unconnected(&m).iter().any(|c| c.pipe() == far));
        assert_eq!(crate::fixturespec::sink_of(&m, m.get(far).unwrap()), None);
    }

    #[test]
    fn a_short_upright_piece_left_free_on_a_junction_is_told() {
        let node = [0.0, 0.0, -0.661];
        let m = model(&[
            ("K", "KG", 110.0, [-1.0, 1.0, -0.6], node),
            ("K", "KG", 110.0, node, [1.0, -1.0, -0.7]),
            ("K", "KG", 110.0, [3.0, 0.0, -0.6], node),
            ("K", "KG", 110.0, node, [0.0, 0.0, -0.639]),
        ]);
        let checks = drain_checks(&m);
        let stray: Vec<_> = checks
            .iter()
            .filter(|c| matches!(c, DrainCheck::Stray { .. }))
            .collect();
        assert_eq!(stray.len(), 1, "{checks:?}");
        assert!(
            !checks
                .iter()
                .any(|c| matches!(c, DrainCheck::NoPiece { .. })),
            "{checks:?}"
        );
        // a riser of a metre on it is no left-over
        let m = model(&[
            ("K", "KG", 110.0, [-1.0, 1.0, -0.6], node),
            ("K", "KG", 110.0, node, [1.0, -1.0, -0.7]),
            ("K", "KG", 110.0, [3.0, 0.0, -0.6], node),
            ("K", "KG", 110.0, node, [0.0, 0.0, 0.4]),
        ]);
        assert!(!drain_checks(&m)
            .iter()
            .any(|c| matches!(c, DrainCheck::Stray { .. })));
    }
}
