//! Thermal transmittance U of a layered build-up (walls, floors, roofs),
//! by STN EN ISO 6946 / STN 73 0540-2: the layers' thermal resistances
//! R = d / λ added to the surface resistances Rsi and Rse,
//! U = 1 / (Rsi + Σ d/λ + Rse).
//!
//! The surface resistances are those the heat loss calculation already
//! counts with (STN EN ISO 6946, tab. 7): Rsi 0,10 for heat flowing up,
//! 0,13 across, 0,17 down; Rse 0,04 outside, Rse = Rsi towards another
//! room and 0 against the ground.
//!
//! A layer of function "Air gap" is a ventilated cavity (with battens
//! as its material or none): it and the layers outside it are left out
//! and the surface outside counts as an inner one (STN EN ISO 6946,
//! well-ventilated air layer), as PilonDesigner leaves out its `vent`
//! layers. A counted layer whose material has no λ, or that has no
//! material, leaves U unknown and is named so it can be filled in.

use crate::assembly::{Assembly, AssemblyUse, LayerFunction};
use crate::{Element, ElementKind, Model};
use serde::{Deserialize, Serialize};

/// Which way heat flows through the build-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HeatFlow {
    /// Upwards: roofs, ceilings under a cold attic.
    Up,
    /// Across: walls.
    Horizontal,
    /// Downwards: floors over outside air or the ground.
    Down,
}

impl HeatFlow {
    pub const ALL: [HeatFlow; 3] = [HeatFlow::Up, HeatFlow::Horizontal, HeatFlow::Down];

    pub fn label(self) -> &'static str {
        match self {
            HeatFlow::Up => "Heat flow upwards",
            HeatFlow::Horizontal => "Heat flow horizontal",
            HeatFlow::Down => "Heat flow downwards",
        }
    }

    /// Rsi, m²K/W (STN EN ISO 6946, tab. 7).
    pub fn rsi(self) -> f64 {
        match self {
            HeatFlow::Up => 0.10,
            HeatFlow::Horizontal => 0.13,
            HeatFlow::Down => 0.17,
        }
    }
}

/// What lies on the outer side of the build-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Outside {
    /// Outside air: Rse 0,04.
    Exterior,
    /// Another room, heated or not: Rse = Rsi.
    Interior,
    /// The ground: Rse 0 (the ground's own resistance not counted).
    Ground,
}

impl Outside {
    pub const ALL: [Outside; 3] = [Outside::Exterior, Outside::Interior, Outside::Ground];

    pub fn label(self) -> &'static str {
        match self {
            Outside::Exterior => "Outside air",
            Outside::Interior => "Another room",
            Outside::Ground => "Ground contact",
        }
    }

    /// Rse, m²K/W, for heat flowing `flow`.
    pub fn rse(self, flow: HeatFlow) -> f64 {
        match self {
            Outside::Exterior => 0.04,
            Outside::Interior => flow.rsi(),
            Outside::Ground => 0.0,
        }
    }
}

/// The boundary conditions an assembly's U is counted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Boundary {
    pub flow: HeatFlow,
    pub outside: Outside,
}

impl Boundary {
    /// What a build-up of `usage` usually is: an outside wall, a floor
    /// over outside air, a roof.
    pub fn default_for(usage: AssemblyUse) -> Boundary {
        let flow = match usage {
            AssemblyUse::Wall => HeatFlow::Horizontal,
            AssemblyUse::Floor => HeatFlow::Down,
            AssemblyUse::Roof | AssemblyUse::Ceiling => HeatFlow::Up,
        };
        Boundary {
            flow,
            outside: Outside::Exterior,
        }
    }

    /// What `a` is counted for: its own setting, else what the Slovak
    /// base wrote in its description (PilonDesigner's boundary: an inner
    /// or a ground-contact build-up), else its use's usual.
    pub fn of(a: &Assembly) -> Boundary {
        if let Some(b) = a.thermal {
            return b;
        }
        let mut b = Boundary::default_for(a.usage);
        if a.description.contains("vnútorná konštrukcia") {
            b.outside = Outside::Interior;
        } else if a.description.contains("konštrukcia pri teréne") {
            b.outside = Outside::Ground;
        }
        b
    }

    pub fn rsi(self) -> f64 {
        self.flow.rsi()
    }

    pub fn rse(self) -> f64 {
        self.outside.rse(self.flow)
    }

    /// Whether the outer side is the last layer: layers run from the
    /// exterior of a wall and from the top of a slab or roof, so heat
    /// flowing down leaves through the underside.
    fn outside_last(self) -> bool {
        self.flow == HeatFlow::Down
    }
}

/// One layer's share.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerR {
    pub index: usize,
    pub name: String,
    /// m.
    pub thickness: f64,
    /// W/(m·K).
    pub lambda: Option<f64>,
    /// m²K/W; none when its λ is unknown or it doesn't count.
    pub r: Option<f64>,
    /// Outside a ventilated air gap, or the gap itself: not counted.
    pub skipped: bool,
}

/// The U of a build-up and how it was reached.
#[derive(Clone, Debug, PartialEq)]
pub struct Thermal {
    pub boundary: Boundary,
    pub layers: Vec<LayerR>,
    /// Surface resistances used, m²K/W (Rse is Rsi past a ventilated
    /// gap).
    pub rsi: f64,
    pub rse: f64,
    /// Σ d/λ of the counted layers, m²K/W.
    pub r: f64,
    /// Rsi + R + Rse, m²K/W.
    pub r_total: f64,
    /// W/(m²K); none while a counted layer's λ is unknown.
    pub u: Option<f64>,
}

impl Thermal {
    /// The layers holding U back.
    pub fn missing(&self) -> Vec<&LayerR> {
        self.layers
            .iter()
            .filter(|l| !l.skipped && l.r.is_none())
            .collect()
    }
}

fn lambda_of(model: &Model, m: crate::ElementId) -> (String, Option<f64>) {
    match model.get(m) {
        Some(e) => match &e.kind {
            ElementKind::Material(mat) => (e.name.clone(), mat.lambda.filter(|x| *x > 0.0)),
            _ => (e.name.clone(), None),
        },
        None => (String::new(), None),
    }
}

/// The U of assembly `a` for `boundary` (its own when none).
pub fn of_assembly(model: &Model, a: &Assembly, boundary: Option<Boundary>) -> Thermal {
    let b = boundary.unwrap_or_else(|| Boundary::of(a));
    let n = a.layers.len();
    // the ventilated gap nearest the inside cuts off all beyond it
    let order: Vec<usize> = if b.outside_last() {
        (0..n).collect()
    } else {
        (0..n).rev().collect()
    };
    let mut cut = None;
    for &i in &order {
        let l = &a.layers[i];
        if l.function == LayerFunction::AirGap && l.thickness > 0.0 {
            cut = Some(i);
            break;
        }
    }
    let beyond = |i: usize| match cut {
        None => false,
        Some(c) if b.outside_last() => i >= c,
        Some(c) => i <= c,
    };
    let mut layers = vec![];
    let mut r = 0.0;
    let mut known = true;
    for (i, l) in a.layers.iter().enumerate() {
        let (name, lambda) = match l.material {
            Some(m) => lambda_of(model, m),
            None => (l.function.label().to_string(), None),
        };
        let skipped = beyond(i) || l.thickness <= 0.0;
        let lr = if skipped {
            None
        } else {
            lambda.map(|x| l.thickness / x)
        };
        if !skipped {
            match lr {
                Some(x) => r += x,
                None => known = false,
            }
        }
        layers.push(LayerR {
            index: i,
            name,
            thickness: l.thickness,
            lambda,
            r: lr,
            skipped,
        });
    }
    let rsi = b.rsi();
    // past a ventilated gap the outer surface is sheltered like an
    // inner one
    let rse = if cut.is_some() { b.flow.rsi() } else { b.rse() };
    let r_total = rsi + r + rse;
    Thermal {
        boundary: b,
        layers,
        rsi,
        rse,
        r,
        r_total,
        u: (known && r_total > 0.0).then_some(1.0 / r_total),
    }
}

/// The U of a wall, slab or roof: of its assembly, or of its one
/// material through its thickness; of a column or beam wrapped in
/// insulation, across it (see [`crate::wrap::layers_across`]). None for
/// other elements and for those of no material.
pub fn of_element(model: &Model, e: &Element) -> Option<Thermal> {
    let mut t = of_sizes(model, e)?;
    // a free form's U typed by hand
    if let Some(u) = crate::freeform::typed_u(e) {
        t.u = Some(u);
        t.r_total = 1.0 / u;
        t.r = (t.r_total - t.rsi - t.rse).max(0.0);
    }
    Some(t)
}

fn of_sizes(model: &Model, e: &Element) -> Option<Thermal> {
    if let Some((_, a)) = crate::assembly::assembly_of(model, e) {
        return Some(of_assembly(model, a, None));
    }
    // a column or beam wrapped in insulation: across it, from the outside
    if let Some(layers) = crate::wrap::layers_across(model, e) {
        let a = Assembly::new(
            AssemblyUse::Wall,
            layers
                .into_iter()
                .map(|(m, d)| crate::assembly::Layer::new(LayerFunction::Structure, m, d))
                .collect(),
        );
        return Some(of_assembly(model, &a, None));
    }
    let usage = AssemblyUse::of(&e.kind)?;
    let (material, d) = match &e.kind {
        ElementKind::Wall(w) => (w.material, w.thickness),
        ElementKind::Slab(s) => (s.material, s.thickness),
        ElementKind::Roof(r) => (r.material, r.thickness),
        _ => return None,
    };
    let one = Assembly::new(
        usage,
        vec![crate::assembly::Layer::new(
            LayerFunction::Structure,
            Some(material?),
            d,
        )],
    );
    Some(of_assembly(model, &one, None))
}

/// Timber set into a build-up's insulation, its share of the area: the
/// bottom chords of roof trusses in a ceiling under them, the rafters
/// in a roof insulated between them (George 2026-12-08: "aj u
/// klasického krovu tam budú vnikať krokvy medzi tepelnou izoláciou").
/// Found in the model's members, never assumed.
#[derive(Clone, Debug, PartialEq)]
pub struct Timber {
    pub role: crate::framing::Role,
    /// "45/120", width/depth in mm.
    pub section: String,
    /// The material its λ is of, and whether the member has none of its
    /// own (then the Slovak base's softwood, [`SOFTWOOD`]).
    pub material: String,
    pub assumed: bool,
    pub lambda: Option<f64>,
    /// Its depth into the build-up from the build-up's first layer (the
    /// top of a ceiling or roof, the outside of a wall), m.
    pub from: f64,
    pub to: f64,
    /// Its share of the build-up's area, 0–1.
    pub fraction: f64,
    /// How many members.
    pub count: usize,
}

/// The softwood of the Slovak base library a timber member without a
/// material of its own is taken as (C24 is spruce).
pub const SOFTWOOD: &str = "Drevo mäkké (smrek)";

/// A build-up's thermal resistance with timber in its insulation, by the
/// combined method of STN EN ISO 6946 (6.7.2): the upper limit R'T over
/// parallel paths, the lower R''T over layers of equivalent resistance,
/// RT = (R'T + R''T) / 2 and its largest relative error
/// e = (R'T − R''T) / (2 RT).
#[derive(Clone, Debug, PartialEq)]
pub struct Bridged {
    pub timbers: Vec<Timber>,
    /// m²K/W.
    pub r_upper: f64,
    pub r_lower: f64,
    pub r_total: f64,
    /// RT less Rsi and Rse: the build-up's own R, m²K/W.
    pub r: f64,
    pub u: f64,
    /// e, 0–1.
    pub error: f64,
}

/// `th` (of assembly `a`) with `timbers` in it; none while a λ is
/// unknown or nothing of the timber lies in a counted layer.
pub fn bridged(th: &Thermal, timbers: &[Timber]) -> Option<Bridged> {
    th.u?;
    // the counted layers' spans, from the first layer
    let mut spans = vec![];
    let mut at = 0.0;
    for l in &th.layers {
        let (a, b) = (at, at + l.thickness);
        at = b;
        if !l.skipped && l.thickness > 0.0 {
            spans.push((a, b, l.lambda?));
        }
    }
    let ts: Vec<&Timber> = timbers
        .iter()
        .filter(|t| {
            t.fraction > 0.0
                && spans
                    .iter()
                    .any(|(a, b, _)| t.from.max(*a) < t.to.min(*b) - 1e-6)
        })
        .collect();
    if ts.is_empty() {
        return None;
    }
    let lam: Vec<f64> = ts.iter().map(|t| t.lambda).collect::<Option<_>>()?;
    // slices at every layer border and every timber's top and bottom
    let mut cuts: Vec<f64> = spans.iter().flat_map(|s| [s.0, s.1]).collect();
    for t in &ts {
        cuts.push(t.from);
        cuts.push(t.to);
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let mut slices = vec![];
    for w in cuts.windows(2) {
        let mid = (w[0] + w[1]) / 2.0;
        if let Some((_, _, l)) = spans.iter().find(|(a, b, _)| *a <= mid && mid < *b) {
            slices.push((w[1] - w[0], *l, mid));
        }
    }
    // the sections: each timber in or not (members crossing one another
    // lie independently), with its share of the area
    let n = ts.len().min(6);
    let sections: Vec<(f64, Vec<bool>)> = (0..1usize << n)
        .map(|m| {
            let has: Vec<bool> = (0..n).map(|i| m & (1 << i) != 0).collect();
            let f = (0..n)
                .map(|i| {
                    if has[i] {
                        ts[i].fraction
                    } else {
                        1.0 - ts[i].fraction
                    }
                })
                .product::<f64>();
            (f, has)
        })
        .filter(|s| s.0 > 0.0)
        .collect();
    let r_of = |d: f64, l: f64, mid: f64, has: &[bool]| -> f64 {
        let wood = (0..n).find(|&i| has[i] && ts[i].from <= mid && mid < ts[i].to);
        d / wood.map_or(l, |i| lam[i])
    };
    let surf = th.rsi + th.rse;
    let mut inv = 0.0;
    for (f, has) in &sections {
        let rt = surf + slices.iter().map(|s| r_of(s.0, s.1, s.2, has)).sum::<f64>();
        inv += f / rt;
    }
    let r_upper = 1.0 / inv;
    let r_lower = surf
        + slices
            .iter()
            .map(|s| {
                1.0 / sections
                    .iter()
                    .map(|(f, has)| f / r_of(s.0, s.1, s.2, has))
                    .sum::<f64>()
            })
            .sum::<f64>();
    let r_total = (r_upper + r_lower) / 2.0;
    Some(Bridged {
        timbers: ts.into_iter().cloned().collect(),
        r_upper,
        r_lower,
        r_total,
        r: r_total - surf,
        u: 1.0 / r_total,
        error: (r_upper - r_lower) / (2.0 * r_total),
    })
}

/// The timber in the insulation of every ceiling and roof built of
/// assembly `asm`: the framing members whose section reaches into the
/// build-up over it, their shares of its area added up over all of them
/// (a ceiling: the trusses' bottom chords, joists, collars; a roof: its
/// rafters). Also the elements it was found in.
pub fn timbers_of_assembly(
    model: &Model,
    asm: crate::ElementId,
) -> (Vec<Timber>, Vec<crate::ElementId>) {
    let mut area = 0.0;
    let mut found: Vec<(Timber, f64)> = vec![];
    let mut elements = vec![];
    for e in model.iter() {
        if crate::assembly::assembly_of(model, e).map(|(a, _)| a.id) != Some(asm) {
            continue;
        }
        let Some((a, list)) = timber_in(model, e) else {
            continue;
        };
        elements.push(e.id);
        area += a;
        for (t, w) in list {
            match found.iter_mut().find(|(x, _)| same_timber(x, &t)) {
                Some((x, ww)) => {
                    x.count += t.count;
                    *ww += w;
                }
                None => found.push((t, w)),
            }
        }
    }
    let out = found
        .into_iter()
        .map(|(mut t, w)| {
            t.fraction = if area > 0.0 { (w / area).min(1.0) } else { 0.0 };
            t
        })
        .collect();
    (out, elements)
}

fn same_timber(a: &Timber, b: &Timber) -> bool {
    a.role == b.role
        && a.section == b.section
        && a.material == b.material
        && (a.from - b.from).abs() < 0.005
        && (a.to - b.to).abs() < 0.005
}

/// A ceiling's or roof's area in plan, m², and the timber in its build-up
/// with each kind's area in plan, m².
fn timber_in(model: &Model, e: &Element) -> Option<(f64, Vec<(Timber, f64)>)> {
    use glam::DVec2;
    enum Host {
        Ceiling {
            top: f64,
        },
        Roof {
            base: f64,
            faces: Vec<crate::members::RoofFace>,
        },
    }
    let (outline, thickness, host) = match &e.kind {
        ElementKind::Ceiling(c) => {
            let o = c.outline(model)?;
            let (_, z1) = c.span(model);
            (o, c.thickness, Host::Ceiling { top: z1 })
        }
        ElementKind::Roof(r) => (
            r.boundary.clone(),
            r.thickness,
            Host::Roof {
                base: r.base(model),
                faces: r.faces(),
            },
        ),
        _ => return None,
    };
    if outline.len() < 3 || thickness <= 0.0 {
        return None;
    }
    let area = crate::polygon::signed_area2(&outline).abs() / 2.0;
    let softwood = model.iter().find_map(|m| match &m.kind {
        ElementKind::Material(mat) if m.name == SOFTWOOD => Some(mat.lambda.filter(|x| *x > 0.0)),
        _ => None,
    });
    let mut out: Vec<(Timber, f64)> = vec![];
    for m in model.iter() {
        let ElementKind::Beam(b) = &m.kind else {
            continue;
        };
        let Some(f) = crate::framing::of(m) else {
            continue;
        };
        if !f.role.is_timber() || b.piece.is_some() {
            continue;
        }
        let (a3, b3) = b.axis(model);
        let len = a3.truncate().distance(b3.truncate());
        if len < 1e-6 {
            continue;
        }
        // its section's up: square to its axis in the upright plane
        // through it, unless drawn on a slope
        let d3 = (b3 - a3).normalize_or_zero();
        let up =
            b.up.unwrap_or_else(|| glam::DVec3::Z - d3 * d3.z)
                .normalize_or(glam::DVec3::Z);
        let steps = (len / 0.05).ceil().max(1.0) as usize;
        let (mut w, mut from_w, mut to_w) = (0.0, 0.0, 0.0);
        for k in 0..steps {
            let s = (k as f64 + 0.5) / steps as f64;
            let p3 = a3.lerp(b3, s);
            let p: DVec2 = p3.truncate();
            if !crate::polygon::contains(&outline, p) {
                continue;
            }
            let (from, to) = match &host {
                Host::Ceiling { top } => {
                    // its section upright
                    let h = b.depth / up.z.abs().max(0.05);
                    let from = top - p3.z;
                    (from, from + h)
                }
                Host::Roof { base, faces } => {
                    let Some(face) = faces
                        .iter()
                        .find(|f| crate::polygon::contains(&f.outline, p))
                    else {
                        continue;
                    };
                    let n = glam::DVec3::new(-face.g.x, -face.g.y, 1.0).normalize();
                    let under = base + face.z(p);
                    let from = thickness - (p3.z - under) * n.z;
                    (from, from + b.depth * up.dot(n).abs())
                }
            };
            let (from, to) = (from.max(0.0), to.min(thickness));
            if to - from < 0.001 {
                continue;
            }
            let dl = len / steps as f64;
            w += b.width * dl;
            from_w += from * dl;
            to_w += to * dl;
        }
        if w <= 0.0 {
            continue;
        }
        let run = w / b.width;
        let (from, to) = (from_w / run, to_w / run);
        let own = b.material.and_then(|id| model.get(id));
        let (material, lambda, assumed) = match own {
            Some(me) => match &me.kind {
                ElementKind::Material(mat) => {
                    (me.name.clone(), mat.lambda.filter(|x| *x > 0.0), false)
                }
                _ => (me.name.clone(), None, false),
            },
            None => (SOFTWOOD.to_string(), softwood.flatten(), true),
        };
        let t = Timber {
            role: f.role,
            section: format!("{:.0}/{:.0}", b.width * 1000.0, b.depth * 1000.0),
            material,
            assumed,
            lambda,
            from,
            to,
            fraction: 0.0,
            count: 1,
        };
        match out.iter_mut().find(|(x, _)| same_timber(x, &t)) {
            Some((x, ww)) => {
                x.count += 1;
                *ww += w;
            }
            None => out.push((t, w)),
        }
    }
    Some((area, out))
}

/// A concrete member set into a wall's load-bearing core (a ring beam,
/// a monolithic RC lintel, an RC column in the wall), with whatever
/// insulation or VELOX boards were laid into its formwork: where it is
/// on the wall's face and the build-up across the wall there.
#[derive(Clone, Debug, PartialEq)]
pub struct Insert {
    pub element: crate::ElementId,
    /// "ŽB stužujúci veniec + VELOX WSC-EPS 85 zvonka".
    pub name: String,
    /// Along the wall from its start, m.
    pub along: (f64, f64),
    /// Its bottom and top, m above ±0.
    pub z: (f64, f64),
    /// The wall's build-up with its core taken by the member's layers,
    /// from the exterior in.
    pub assembly: Assembly,
}

/// The concrete members in the core of wall `wall` (see [`Insert`]), so
/// heat loss counts the wall's face over them with their own build-up
/// (George 2026-11-27) instead of the masonry's.
pub fn inserts(model: &Model, wall: crate::ElementId) -> Vec<Insert> {
    let Some(we) = model.get(wall) else {
        return vec![];
    };
    let ElementKind::Wall(w) = &we.kind else {
        return vec![];
    };
    let (ext, int) = crate::walls::core_span(model, w);
    let core = (int - ext).abs();
    let d = w.direction();
    let along = |pts: &[glam::DVec2]| {
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for p in pts {
            let t = (*p - w.start).dot(d);
            lo = lo.min(t);
            hi = hi.max(t);
        }
        (lo, hi)
    };
    let mut out = vec![];
    for e in model.iter() {
        let (on_wall, span, z, own, width) = match &e.kind {
            ElementKind::Beam(b) if b.piece.is_none() => {
                let host = match &b.lintel {
                    Some(l) if l.cast.is_some() => {
                        l.opening.and_then(|o| match model.get(o).map(|x| &x.kind) {
                            Some(ElementKind::Opening(o)) => Some(o.host),
                            _ => None,
                        })
                    }
                    Some(_) => None,
                    None if e.name == crate::masonry::RING_BEAM => {
                        crate::masonry::ring_wall(model, b)
                    }
                    None => None,
                };
                let top = b.top(model);
                (
                    host == Some(wall),
                    along(&b.outline()),
                    (top - b.depth, top),
                    b.material,
                    b.width,
                )
            }
            ElementKind::Column(c) if c.piece.is_none() => {
                let Some(iw) = c.in_wall.as_ref().filter(|iw| iw.of.is_none()) else {
                    continue;
                };
                let base = crate::members::elevation(model, c.level) + c.base_offset;
                let crate::Profile::Rectangle { depth, .. } = c.profile else {
                    continue;
                };
                (
                    iw.wall == wall,
                    along(&c.outline()),
                    (base, base + c.height_in(model)),
                    c.material,
                    depth,
                )
            }
            _ => continue,
        };
        if !on_wall {
            continue;
        }
        // across the core, from the exterior in
        let mut layers: Vec<(Option<crate::ElementId>, f64)> =
            crate::wrap::layers_across(model, e).unwrap_or_else(|| vec![(own, width)]);
        let taken: f64 = layers.iter().map(|l| l.1).sum();
        // what of the core it leaves (a shuttering block) stays masonry
        let wall_asm = crate::assembly::assembly_of(model, we).map(|(_, a)| a.clone());
        let core_mat = wall_asm
            .as_ref()
            .map(|a| a.layers[a.core().0].material)
            .unwrap_or(w.material);
        if core - taken > 1e-3 {
            layers.insert(0, (core_mat, core - taken));
        }
        let mine = layers
            .into_iter()
            .map(|(m, t)| crate::assembly::Layer::new(LayerFunction::Structure, m, t));
        let assembly = match wall_asm {
            Some(a) => {
                let (i, j) = a.core();
                let mut l: Vec<_> = a.layers[..i].to_vec();
                l.extend(mine);
                l.extend(a.layers[j + 1..].iter().cloned());
                let mut x = a.clone();
                x.layers = l;
                x
            }
            None => Assembly::new(AssemblyUse::Wall, mine.collect()),
        };
        let note = match &e.kind {
            ElementKind::Beam(_) => crate::masonry::insulation_note(model, e.id),
            _ => String::new(),
        };
        let name = match &e.kind {
            ElementKind::Beam(b) if b.lintel.is_some() => crate::masonry::RC_LINTEL.to_string(),
            _ => e.name.clone(),
        };
        out.push(Insert {
            element: e.id,
            name: format!("{name}{note}"),
            along: span,
            z,
            assembly,
        });
    }
    out
}

/// "0,245" — U or R as the editor and the lists show it.
pub fn shown(v: f64) -> String {
    format!("{v:.3}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assembly::Layer;
    use crate::element::Material;

    struct M(crate::Document);
    impl M {
        fn model(&self) -> &Model {
            self.0.model()
        }
    }
    fn new_model() -> M {
        M(crate::Document::new())
    }
    fn mat(model: &mut M, name: &str, lambda: Option<f64>) -> crate::ElementId {
        let m = Material {
            lambda,
            ..Default::default()
        };
        let e = Element::new(name, ElementKind::Material(m));
        let id = e.id;
        model
            .0
            .commit(crate::Transaction::new("m").insert(e))
            .unwrap();
        id
    }

    #[test]
    fn a_wall_adds_up_its_layers() {
        let mut model = new_model();
        let eps = mat(&mut model, "EPS", Some(0.04));
        let brick = mat(&mut model, "Brick", Some(0.2));
        let a = Assembly::new(
            AssemblyUse::Wall,
            vec![
                Layer::new(LayerFunction::Insulation, Some(eps), 0.1),
                Layer::new(LayerFunction::Structure, Some(brick), 0.3),
            ],
        );
        let t = of_assembly(model.model(), &a, None);
        // 0,13 + 2,5 + 1,5 + 0,04
        assert!((t.r - 4.0).abs() < 1e-12);
        assert!((t.r_total - 4.17).abs() < 1e-12);
        assert!((t.u.unwrap() - 1.0 / 4.17).abs() < 1e-12);
    }

    #[test]
    fn an_unknown_lambda_leaves_u_open() {
        let mut model = new_model();
        let x = mat(&mut model, "X", None);
        let a = Assembly::new(
            AssemblyUse::Wall,
            vec![Layer::new(LayerFunction::Structure, Some(x), 0.3)],
        );
        let t = of_assembly(model.model(), &a, None);
        assert_eq!(t.u, None);
        assert_eq!(t.missing().len(), 1);
    }

    #[test]
    fn a_ventilated_gap_cuts_off_the_cladding() {
        let mut model = new_model();
        let board = mat(&mut model, "Board", Some(0.2));
        let wool = mat(&mut model, "Wool", Some(0.04));
        // a roof from the top: tiles (no λ), ventilated gap, wool, board
        let tiles = mat(&mut model, "Tiles", None);
        let a = Assembly::new(
            AssemblyUse::Roof,
            vec![
                Layer::new(LayerFunction::Finish, Some(tiles), 0.02),
                Layer::new(LayerFunction::AirGap, None, 0.04),
                Layer::new(LayerFunction::Insulation, Some(wool), 0.2),
                Layer::new(LayerFunction::Finish, Some(board), 0.02),
            ],
        );
        let t = of_assembly(model.model(), &a, None);
        assert!(t.layers[0].skipped && t.layers[1].skipped);
        // Rsi 0,10 up, R 5,0 + 0,1, Rse = Rsi
        assert!((t.r_total - 5.3).abs() < 1e-12);
        assert!(t.u.is_some());
    }

    /// The ceiling under the trusses of RD Baláž (George 2026-12-08):
    /// SDK 15, PE, MW 50 + 120 + 200 with a bottom chord 45/120 every
    /// 1,0 m in the 120, counted by hand by STN EN ISO 6946, 6.7.2.
    #[test]
    fn the_combined_method_takes_the_chords_in_the_wool() {
        let mut model = new_model();
        let mw = mat(&mut model, "MW", Some(0.035));
        let pe = mat(&mut model, "PE", Some(0.35));
        let sdk = mat(&mut model, "SDK", Some(0.25));
        let a = Assembly::new(
            AssemblyUse::Ceiling,
            vec![
                Layer::new(LayerFunction::Insulation, Some(mw), 0.20),
                Layer::new(LayerFunction::Insulation, Some(mw), 0.12),
                Layer::new(LayerFunction::Insulation, Some(mw), 0.05),
                Layer::new(LayerFunction::Membrane, Some(pe), 0.001),
                Layer::new(LayerFunction::Finish, Some(sdk), 0.015),
            ],
        );
        let th = of_assembly(model.model(), &a, None);
        let chord = Timber {
            role: crate::framing::Role::Truss,
            section: "45/120".into(),
            material: "C24".into(),
            assumed: false,
            lambda: Some(0.13),
            from: 0.20,
            to: 0.32,
            fraction: 0.045,
            count: 1,
        };
        let b = bridged(&th, &[chord]).unwrap();
        // by hand: R'T 10,6294, R''T 10,4011, RT 10,5152
        let base = 0.015 / 0.25 + 0.001 / 0.35 + 0.25 / 0.035;
        let (ra, rb) = (0.14 + base + 0.12 / 0.13, 0.14 + base + 0.12 / 0.035);
        let upper = 1.0 / (0.045 / ra + 0.955 / rb);
        let lower = 0.14 + base + 0.12 / (0.045 * 0.13 + 0.955 * 0.035);
        assert!((b.r_upper - upper).abs() < 1e-9, "{} {upper}", b.r_upper);
        assert!((b.r_lower - lower).abs() < 1e-9, "{} {lower}", b.r_lower);
        assert!((b.r_total - 10.5152).abs() < 1e-3, "{}", b.r_total);
        assert!((b.r - (b.r_total - 0.14)).abs() < 1e-12);
        assert!(b.r < th.r && b.error < 0.02);
        // timber outside every counted layer is no bridge
        let mut above = bridged(&th, &[]).is_none();
        let t = Timber {
            from: 0.5,
            to: 0.6,
            ..b.timbers[0].clone()
        };
        above &= bridged(&th, &[t]).is_none();
        assert!(above);
    }

    /// A roof insulated between its rafters (George 2026-12-08: "aj u
    /// klasického krovu tam budú vnikať krokvy medzi tepelnou
    /// izoláciou"): the rafters drawn in it are found with their depth in
    /// the build-up and their share of its area.
    #[test]
    fn the_rafters_in_a_roofs_insulation_are_found() {
        use crate::members::{Roof, RoofShape};
        use crate::{Beam, Level, Transaction};
        use glam::DVec2;
        let mut model = new_model();
        let tile = mat(&mut model, "Tile", None);
        let mw = mat(&mut model, "MW", Some(0.035));
        let sdk = mat(&mut model, "SDK", Some(0.25));
        let _wood = mat(&mut model, SOFTWOOD, Some(0.13));
        let asm = Assembly::new(
            AssemblyUse::Roof,
            vec![
                Layer::new(LayerFunction::Finish, Some(tile), 0.03),
                Layer::new(LayerFunction::AirGap, None, 0.05),
                Layer::new(LayerFunction::Insulation, Some(mw), 0.16),
                Layer::new(LayerFunction::Finish, Some(sdk), 0.015),
            ],
        );
        let t = asm.total();
        let ae = Element::new("Strecha", ElementKind::Assembly(asm.clone()));
        let lv = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let mut r = Roof::new(
            l,
            vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(10.0, 0.0),
                DVec2::new(10.0, 8.0),
                DVec2::new(0.0, 8.0),
            ],
            RoofShape::Gable,
        );
        r.pitch = 30.0;
        r.overhang = 0.5;
        r.base_offset = 3.0;
        r.thickness = t;
        r.assembly = Some(ae.id);
        let faces = r.faces();
        let base = 3.0;
        let cos = 30f64.to_radians().cos();
        let mut tx = Transaction::new("t").insert(lv).insert(ae);
        let re = Element::new("Strecha", ElementKind::Roof(r));
        let roof_id = re.id;
        tx = tx.insert(re);
        // rafters 80/160 every 1,0 m, their tops 80 mm under the roof's
        // top (under the tiles and the gap), both slopes
        let mut n = 0;
        for i in 0..10 {
            let x = 0.5 + i as f64;
            for (y0, y1) in [(0.01, 3.99), (7.99, 4.01)] {
                let (p0, p1) = (DVec2::new(x, y0), DVec2::new(x, y1));
                let f = faces
                    .iter()
                    .find(|f| crate::polygon::contains(&f.outline, p0))
                    .unwrap();
                let top = |p: DVec2| base + f.z(p) + (t - 0.08) / cos;
                let mut b = Beam::new(l, p0, p1);
                b.width = 0.08;
                b.depth = 0.16;
                b.top_offset = 3.0 - top(p0);
                b.rise = [0.0, top(p1) - top(p0)];
                let mut fr = crate::framing::Framing::new(crate::framing::Role::Rafter);
                fr.section = "80/160".into();
                let mut e = Element::new("krokva", ElementKind::Beam(b));
                crate::framing::apply(&mut e, fr);
                if let ElementKind::Beam(b) = &mut e.kind {
                    b.width = 0.08;
                    b.depth = 0.16;
                }
                tx = tx.insert(e);
                n += 1;
            }
        }
        model.0.commit(tx).unwrap();
        let m = model.model();
        let asm_id = match &m.get(roof_id).unwrap().kind {
            ElementKind::Roof(r) => r.assembly.unwrap(),
            _ => unreachable!(),
        };
        let (ts, on) = timbers_of_assembly(m, asm_id);
        assert_eq!(on, vec![roof_id]);
        assert_eq!(ts.len(), 1, "{ts:?}");
        let r = &ts[0];
        assert_eq!(r.count, n);
        assert!(r.assumed && r.lambda == Some(0.13));
        assert!((r.from - 0.08).abs() < 0.002, "{}", r.from);
        assert!((r.to - 0.24).abs() < 0.002, "{}", r.to);
        // 80 mm in every metre, the rafters ending 10 mm short each side
        assert!(
            (r.fraction - 0.08 * 3.98 / 4.0).abs() < 0.002,
            "{}",
            r.fraction
        );
        let th = of_assembly(m, &asm, None);
        let b = bridged(&th, &ts).unwrap();
        assert!(b.r < th.r && b.r_lower <= b.r_upper, "{b:?}");
    }

    #[test]
    fn a_floor_loses_heat_through_its_underside() {
        let mut model = new_model();
        let c = mat(&mut model, "Concrete", Some(1.0));
        let a = Assembly::new(
            AssemblyUse::Floor,
            vec![Layer::new(LayerFunction::Structure, Some(c), 0.2)],
        );
        let t = of_assembly(
            model.model(),
            &a,
            Some(Boundary {
                flow: HeatFlow::Down,
                outside: Outside::Ground,
            }),
        );
        assert!((t.r_total - (0.17 + 0.2)).abs() < 1e-12);
    }
}

#[cfg(test)]
mod sample_tests {
    use crate::{ElementKind, Model};

    #[test]
    fn the_sample_houses_walls_have_u_in_the_data_standard() {
        // every material with a λ, as the Slovak base library gives them
        let mut doc = crate::Document::from_model(crate::sample::sample_house());
        let mut tx = crate::Transaction::new("λ");
        let mats: Vec<crate::Element> = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Material(_)))
            .cloned()
            .collect();
        for before in mats {
            let mut after = before.clone();
            if let ElementKind::Material(m) = &mut after.kind {
                m.lambda = Some(0.5);
            }
            tx = tx.replace(before, after);
        }
        doc.commit(tx).unwrap();
        let model: Model = doc.model().clone();
        let cx = crate::dss::Ctx::new(&model);
        let mut seen = 0;
        for e in model.iter() {
            if !matches!(e.kind, ElementKind::Wall(_) | ElementKind::Slab(_)) {
                continue;
            }
            let Some(u) = super::of_element(&model, e).and_then(|t| t.u) else {
                continue;
            };
            assert!(u > 0.05 && u < 10.0, "{u}");
            if let Some((_, f)) = crate::dss::filled(&model, &cx, e) {
                if let Some(v) = f
                    .iter()
                    .find(|f| f.prop.name == "súčiniteľ prechodu tepla – navrhnutý")
                {
                    assert!(v.value.is_some());
                    seen += 1;
                }
            }
        }
        assert!(seen > 0, "no load-bearing wall or slab got its U");
    }
}

#[cfg(test)]
mod base_tests {
    use crate::ElementKind;

    /// Every build-up of the Slovak base gets its U, inner ones with
    /// Rse = Rsi and the ventilated roofs without their roofing.
    #[test]
    fn the_slovak_base_build_ups_all_have_u() {
        let mut doc = crate::Document::new();
        let tx = crate::skbase::add_base(doc.model());
        doc.commit(tx).unwrap();
        let mut n = 0;
        for e in doc.model().iter() {
            let ElementKind::Assembly(a) = &e.kind else {
                continue;
            };
            let t = super::of_assembly(doc.model(), a, None);
            let missing: Vec<_> = t.missing().iter().map(|l| l.name.clone()).collect();
            eprintln!(
                "{:<70} {:?} U={:?} skipped={}",
                e.name,
                t.boundary,
                t.u.map(super::shown),
                t.layers.iter().filter(|l| l.skipped).count()
            );
            assert!(t.u.is_some(), "{}: {missing:?}", e.name);
            if e.name.starts_with("Šikmá strecha") {
                assert!(t.layers[0].skipped && t.layers[1].skipped, "{}", e.name);
            }
            n += 1;
        }
        assert!(n > 20);
    }
}
