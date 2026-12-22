//! The penetrations the trades' pipes and ducts make through the building,
//! taken over into the architect's and the structural engineer's drawings
//! (George 2026-11-25: "niektoré veci sa budú musieť preberať z profesií do
//! ASR, možno aj STA (prierazy cez nosné steny, cez nosné stropy…), lebo
//! z VZT zostala v architektúre diera v podhľade; a v ASR má byť aj
//! vyvedenie nad strešnú rovinu zobrazené, označené").
//!
//! They are worked out from the pipes as they run, every time a drawing
//! is made, so they follow the trade's design without being kept twice: a
//! wall a pipe runs through, a floor or ceiling slab, a suspended ceiling
//! (podhľad) and the roof. The hole is the pipe's outer size with its
//! insulation and 20 mm of clearance, rounded up to whole centimetres.

use creabim_core::mep::SystemKind;
use creabim_core::viewmodes::Trade;
use creabim_core::{ElementId, ElementKind, Model, Penetration};
use glam::{DVec2, DVec3};

use crate::plan::{Pen, PlanItem};

/// What a pipe passes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Through {
    Wall,
    Slab,
    /// A suspended ceiling (podhľad).
    Ceiling,
    Roof,
    /// A strip footing (základový pás): a water service pipe on its way
    /// in from the meter shaft, in a sleeve (TP BVS 07/2025 čl. VI.2l).
    Footing,
}

/// Where a trade's pipe passes through the building.
#[derive(Clone, Debug)]
pub struct Crossing {
    pub pipe: ElementId,
    /// The wall, slab, ceiling or roof it passes through.
    pub host: ElementId,
    pub through: Through,
    /// The level the host stands on.
    pub host_level: ElementId,
    /// Where its axis passes the host's middle, absolute.
    pub at: DVec3,
    /// The hole: round with its diameter, or a rectangle's width and
    /// height, m.
    pub round: bool,
    pub size: [f64; 2],
    /// The pipe's code in the label: "VZT", "ZTI"…
    pub code: &'static str,
    /// The pipe's own size: "Ø160", "400×200".
    pub pipe_size: String,
    /// Through a wall: how far along it, and the bottom of the hole
    /// above the wall's level.
    pub along: f64,
    pub sill: f64,
    /// The wall's direction there (through a wall).
    pub dir: DVec2,
    /// A load-bearing wall, a slab or a roof: drawn in the structural
    /// drawings too.
    pub bearing: bool,
    /// A pipe in the ground passing a foundation: in a sleeve.
    pub sleeve: bool,
}

/// The trade code a pipe of `kind` is marked with.
pub fn code(kind: SystemKind) -> &'static str {
    match kind {
        SystemKind::Gas => "PLY",
        k => match Trade::of_system(k) {
            Trade::Plumbing => "ZTI",
            Trade::Heating => "VYK",
            Trade::Ventilation => "VZT",
            Trade::MedGas => "MP",
            Trade::Electrical => "ELI",
        },
    }
}

/// Up to whole centimetres, m.
fn whole_cm(v: f64) -> f64 {
    (v * 100.0 - 1e-6).ceil() / 100.0
}

fn mm(v: f64) -> String {
    format!("{}", (v * 1000.0).round() as i64)
}

/// What a hole is made bigger than the pipe with its insulation, m: 20 mm
/// on its size, 10 mm all round (George 2026-11-28: "Prestupy: áno, daj
/// +20 mm").
pub const CLEARANCE: f64 = 0.02;

/// The hole a pipe needs: its outer size with its insulation and the
/// clearance ([`CLEARANCE`]), up to whole centimetres.
fn hole_of(p: &creabim_core::mep::Pipe) -> (bool, [f64; 2], String) {
    let ins = p.insulation() / 1000.0 + CLEARANCE / 2.0;
    match p.height_mm {
        Some(h) => {
            let w = p.nominal_mm / 1000.0;
            let h = h / 1000.0;
            (
                false,
                [whole_cm(w + 2.0 * ins), whole_cm(h + 2.0 * ins)],
                format!("{}×{}", mm(w), mm(h)),
            )
        }
        None => {
            // a duct is named by its outside (Spiro Ø100 is 100 mm
            // across), a pipe by its own size: its outer diameter
            let d = if p.kind().is_air() {
                p.nominal_mm
            } else {
                p.outer_mm.max(p.nominal_mm)
            } / 1000.0;
            (
                true,
                [whole_cm(d + 2.0 * ins); 2],
                format!("Ø{}", p.nominal_mm.round() as i64),
            )
        }
    }
}

/// From what size a pipe's or duct's hole through a wall or a slab is
/// taken over into the architect's and the structural drawings, mm
/// (George 2026-11-27: "prestupy cez steny väčších potrubí, jedno aká
/// profesia"; "patria aj do výkresov STA"; "daj od DN80").
pub const MIN_DIMENSION_MM: f64 = 80.0;

/// A pipe's or duct's own size, mm: a round one's diameter (a pipe's
/// outside where it is known), a rectangular duct's bigger side.
pub fn pipe_dimension_mm(p: &creabim_core::mep::Pipe) -> f64 {
    match p.height_mm {
        Some(h) => p.nominal_mm.max(h),
        None if p.kind().is_air() => p.nominal_mm,
        None => p.outer_mm.max(p.nominal_mm),
    }
}

/// The pipe of `id`.
fn p_of(model: &Model, id: ElementId) -> Option<&creabim_core::mep::Pipe> {
    match &model.get(id)?.kind {
        ElementKind::Pipe(p) => Some(p),
        _ => None,
    }
}

/// A pipe laid in the ground (a water service pipe of PE 100): where it
/// passes a foundation wall or strip it goes in a sleeve, whatever its
/// size (TP BVS 07/2025 čl. VI.2l: "Pri prestupe potrubia prípojky cez múr
/// základov … sa potrubie prípojky vkladá do chráničky").
pub fn sleeved(p: Option<&creabim_core::mep::Pipe>) -> bool {
    p.and_then(|p| creabim_services::pipe_types::by_id(&p.pipe_type))
        .is_some_and(|t| t.in_ground)
}

/// Every place a trade's pipe passes through a wall, a slab, a ceiling or
/// a roof (where no penetration was drawn there by hand), from DN 80
/// through walls and slabs (see [`all_crossings`] for every size).
pub fn crossings(model: &Model) -> Vec<Crossing> {
    let mut out = all_crossings(model);
    // the bigger pipes and ducts only, whatever the trade: from DN 80
    // through walls and slabs (George 2026-11-27); a suspended ceiling's
    // hole and an outlet through the roof whatever their size
    out.retain(|c| match c.through {
        Through::Wall | Through::Slab => p_of(model, c.pipe)
            .map(pipe_dimension_mm)
            .is_some_and(|d| d >= MIN_DIMENSION_MM - 1e-6 || sleeved(p_of(model, c.pipe))),
        Through::Ceiling | Through::Roof | Through::Footing => true,
    });
    out
}

/// Every place a trade's pipe passes through a wall, a slab, a ceiling or
/// a roof, whatever its size (a fire penetration seals the small ones
/// too).
pub fn all_crossings(model: &Model) -> Vec<Crossing> {
    let rules = creabim_core::masonry::rules(model);
    let elev = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
    let mut out: Vec<Crossing> = vec![];
    // holes drawn by hand: a penetration already there
    let mut manual: Vec<Vec<DVec2>> = vec![];
    let mut manual_wall: Vec<(ElementId, f64, f64)> = vec![];
    for e in model.iter() {
        match &e.kind {
            ElementKind::Shaft(sh) if sh.penetration.is_some() => manual.push(sh.boundary.clone()),
            ElementKind::Opening(o) if o.kind == creabim_core::OpeningKind::Hole => {
                manual_wall.push((o.host, o.offset, o.offset + o.width));
            }
            _ => {}
        }
    }
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        // the underfloor heating's pipes pass doorways in their sleeves
        if creabim_core::mep::is_ufh(e) {
            continue;
        }
        let z0 = elev(p.level);
        let a = p.start + DVec3::Z * z0;
        let b = p.end + DVec3::Z * z0;
        let (round, size, pipe_size) = hole_of(p);
        let code = code(p.kind());
        let in_ground = sleeved(Some(p));
        let base = |host: ElementId, through, host_level, at: DVec3, bearing| Crossing {
            pipe: e.id,
            host,
            through,
            host_level,
            at,
            round,
            size,
            code,
            pipe_size: pipe_size.clone(),
            along: 0.0,
            sill: 0.0,
            dir: DVec2::X,
            bearing,
            sleeve: in_ground && matches!(through, Through::Wall | Through::Footing),
        };
        // through something lying flat: where the axis passes height z
        let at_height = |z: f64| -> Option<DVec3> {
            let (lo, hi) = (a.z.min(b.z), a.z.max(b.z));
            if (b.z - a.z).abs() < 1e-6 || z < lo + 1e-6 || z > hi - 1e-6 {
                return None;
            }
            Some(a.lerp(b, (z - a.z) / (b.z - a.z)))
        };
        for h in model.iter() {
            match &h.kind {
                ElementKind::Wall(w) if w.curtain.is_none() && !w.is_arc() => {
                    let (s, t) = (w.start, w.end);
                    let (pa, pb) = (a.truncate(), b.truncate());
                    let d = pb - pa;
                    let wd = t - s;
                    let den = d.perp_dot(wd);
                    if den.abs() < 1e-9 || d.length() < 1e-6 {
                        continue;
                    }
                    let k = (s - pa).perp_dot(wd) / den;
                    let u = (s - pa).perp_dot(d) / den;
                    if !(0.0..=1.0).contains(&k) || !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    let at = a.lerp(b, k);
                    let wb = creabim_core::walls::base_z(model, w);
                    let top = wb + crate::plan::wall_top_height(model, w);
                    if at.z < wb || at.z > top {
                        continue;
                    }
                    let along = u * wd.length();
                    if manual_wall
                        .iter()
                        .any(|(id, u0, u1)| *id == h.id && along > u0 - 0.05 && along < u1 + 0.05)
                    {
                        continue;
                    }
                    let mut c = base(
                        h.id,
                        Through::Wall,
                        w.level,
                        at,
                        creabim_core::masonry::is_bearing(model, w, &rules),
                    );
                    c.along = along;
                    c.dir = wd.normalize();
                    c.sill = at.z - size[1] / 2.0 - elev(w.level);
                    out.push(c);
                }
                ElementKind::Slab(s) => {
                    let top = s.top(elev(s.level));
                    let Some(at) = at_height(top - s.thickness / 2.0) else {
                        continue;
                    };
                    let q = at.truncate();
                    if !creabim_core::polygon::contains(&s.outline(), q)
                        || s.holes
                            .iter()
                            .any(|o| creabim_core::polygon::contains(o, q))
                        || manual.iter().any(|o| creabim_core::polygon::contains(o, q))
                    {
                        continue;
                    }
                    out.push(base(h.id, Through::Slab, s.level, at, true));
                }
                ElementKind::Ceiling(c) => {
                    let (lo, hi) = c.span(model);
                    let Some(at) = at_height((lo + hi) / 2.0) else {
                        continue;
                    };
                    let q = at.truncate();
                    if !c
                        .outline(model)
                        .is_some_and(|o| creabim_core::polygon::contains(&o, q))
                        || manual.iter().any(|o| creabim_core::polygon::contains(o, q))
                    {
                        continue;
                    }
                    out.push(base(h.id, Through::Ceiling, c.level, at, false));
                }
                ElementKind::Footing(f) if f.kind == creabim_core::FootingKind::Strip => {
                    let (s0, t0) = f.line(model);
                    let (pa, pb) = (a.truncate(), b.truncate());
                    let d = pb - pa;
                    let fd = t0 - s0;
                    let den = d.perp_dot(fd);
                    if den.abs() < 1e-9 || d.length() < 1e-6 || fd.length() < 1e-6 {
                        continue;
                    }
                    let k = (s0 - pa).perp_dot(fd) / den;
                    let u = (s0 - pa).perp_dot(d) / den;
                    if !(0.0..=1.0).contains(&k) || !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    let at = a.lerp(b, k);
                    let top = f.top(model);
                    if at.z > top || at.z < top - f.thickness {
                        continue;
                    }
                    let lvl = f.plan_level(model);
                    let mut c = base(h.id, Through::Footing, lvl, at, true);
                    c.along = u * fd.length();
                    c.dir = fd.normalize();
                    // its bottom from ±0,000, as the foundation drawing
                    // gives heights
                    c.sill = at.z - size[1] / 2.0;
                    out.push(c);
                }
                ElementKind::Roof(r) => {
                    // a pipe standing up through it
                    if a.truncate().distance(b.truncate()) > 0.01 {
                        continue;
                    }
                    let q = a.truncate();
                    let rb = r.base(model);
                    let Some(under) = r
                        .faces()
                        .into_iter()
                        .filter(|f| creabim_core::polygon::contains(&f.outline, q))
                        .map(|f| rb + f.z(q))
                        .reduce(f64::max)
                    else {
                        continue;
                    };
                    let Some(at) = at_height(under + r.vertical_thickness() / 2.0)
                        // a pipe ending on the roof's top: its outlet sits on it
                        .or_else(|| {
                            let hi = if a.z > b.z { a } else { b };
                            let lo = a.z.min(b.z);
                            (lo < under && hi.z >= under).then_some(hi)
                        })
                    else {
                        continue;
                    };
                    if manual.iter().any(|o| creabim_core::polygon::contains(o, q)) {
                        continue;
                    }
                    out.push(base(h.id, Through::Roof, r.level, at, true));
                }
                _ => {}
            }
        }
    }
    // a pipe's two pieces meeting in a wall or a slab: once
    let mut kept: Vec<Crossing> = vec![];
    for c in out {
        if !kept
            .iter()
            .any(|k| k.host == c.host && k.at.distance(c.at) < 0.02)
        {
            kept.push(c);
        }
    }
    kept
}

impl Crossing {
    fn pen(&self) -> Penetration {
        Penetration {
            round: self.round,
            size: Some(self.size),
            tag: Some("P".into()),
            ..Default::default()
        }
    }

    /// Its label: "P Ø230 VZT", through a wall with its bottom
    /// "P Ø230 VZT sp. 2 450".
    pub fn label(&self) -> String {
        let p = self.pen();
        let size = p.slab_label();
        let label = match self.through {
            Through::Wall | Through::Footing => {
                let n = (self.sill * 1000.0).round() as i64;
                let s = n.abs().to_string();
                let mut sp = String::new();
                for (i, ch) in s.chars().enumerate() {
                    if i > 0 && (s.len() - i) % 3 == 0 {
                        sp.push(' ');
                    }
                    sp.push(ch);
                }
                let sign = if n < 0 { "-" } else { "" };
                format!("{size} {} sp. {sign}{sp}", self.code)
            }
            _ => format!("{size} {}", self.code),
        };
        if self.sleeve {
            format!("{label} chránička")
        } else {
            label
        }
    }

    /// Its outline in plan: round or the rectangle, square to a wall.
    fn outline(&self) -> Vec<DVec2> {
        let c = self.at.truncate();
        match self.through {
            Through::Wall | Through::Footing => vec![],
            _ => self.pen().slab_outline(c),
        }
    }
}

/// The level right above `level`, if any.
fn level_above(model: &Model, level: ElementId) -> Option<ElementId> {
    let here = model.level(level)?.elevation;
    model
        .levels()
        .map(|(e, l)| (e.id, l.elevation))
        .filter(|(_, z)| *z > here + 1e-6)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

const SIZE: f64 = 2.0;

/// A label up and right of a hole's outline `ring`, clear of the room's
/// name a valve in the middle of the room would sit on.
fn beside(id: ElementId, ring: &[DVec2], label: String, mm: f64) -> PlanItem {
    // a plain label: the plan's declutter moves it off the lines and the
    // other text it would sit on
    let hi = ring.iter().fold(DVec2::splat(f64::MIN), |m, q| m.max(*q));
    let w = crate::paper::text_width(&label, 2.5) * mm;
    PlanItem::Label {
        id,
        at: hi + DVec2::new(w / 2.0 + 1.0 * mm, 2.0 * mm),
        text: label,
    }
}

/// How a floor plan shows one crossing: its outline and mark, where its
/// label's leader points and the label's text.
struct Shown {
    pen: Pen,
    ring: Vec<DVec2>,
    /// The broken line of a slab's mark; for a wall, the cross.
    mark: Vec<DVec2>,
    crossed: bool,
    /// The penetration's middle: the label's leader ends here.
    anchor: DVec2,
    label: String,
    /// Where the label sits until it is dragged, from `anchor`, paper mm.
    home: DVec2,
}

/// Whether a plan of `level` cut at `cut_height` shows crossing `c`, and
/// how (a structural plan only what passes load-bearing walls and slabs).
fn shown(
    model: &Model,
    c: &Crossing,
    level: ElementId,
    cut_height: f64,
    structural: bool,
) -> Option<Shown> {
    let here = model.level(level)?.elevation;
    let above = level_above(model, level);
    let top = above
        .and_then(|l| model.level(l))
        .map_or(f64::MAX, |l| l.elevation);
    if structural && !c.bearing {
        return None;
    }
    match c.through {
        Through::Wall => {
            let Some(ElementKind::Wall(w)) = model.get(c.host).map(|h| &h.kind) else {
                return None;
            };
            // the walls of this storey
            if c.at.z < here - 1e-6 || c.at.z > top + 1e-6 {
                return None;
            }
            crate::plan::wall_rise(model, w, level, cut_height)?;
            let cut = here + cut_height;
            let (lo, hi) = (c.at.z - c.size[1] / 2.0, c.at.z + c.size[1] / 2.0);
            let pen = if lo > cut {
                Pen::Overhead
            } else if hi < cut {
                Pen::Hidden
            } else {
                Pen::Symbol
            };
            let n = c.dir.perp();
            let half = w.thickness / 2.0;
            // onto the wall's centreline
            let (u, _) = w.along(c.at.truncate());
            let mid = w.place(u, 0.0);
            let hw = c.size[0] / 2.0;
            let ring = vec![
                mid - c.dir * hw - n * half,
                mid + c.dir * hw - n * half,
                mid + c.dir * hw + n * half,
                mid - c.dir * hw + n * half,
            ];
            // out from the wall's face, a little along it
            let side = if n.y < -0.1 || (n.y.abs() <= 0.1 && n.x < 0.0) {
                -n
            } else {
                n
            };
            Some(Shown {
                pen,
                ring,
                mark: vec![],
                crossed: pen == Pen::Symbol,
                anchor: mid,
                label: c.label(),
                home: side * 8.0 + c.dir * 6.0,
            })
        }
        Through::Footing => {
            // in the foundation plan, whose cut passes through the
            // footings (or just over them): across the strip, cut and
            // crossed
            let Some(ElementKind::Footing(f)) = model.get(c.host).map(|h| &h.kind) else {
                return None;
            };
            let cut = here + cut_height;
            let top = f.top(model);
            if cut < top - f.thickness - 1e-6 || cut > top + 0.5 {
                return None;
            }
            let n = c.dir.perp();
            let half = f.width / 2.0;
            let (s0, _) = f.line(model);
            let mid = s0 + c.dir * c.along;
            let hw = c.size[0] / 2.0;
            let ring = vec![
                mid - c.dir * hw - n * half,
                mid + c.dir * hw - n * half,
                mid + c.dir * hw + n * half,
                mid - c.dir * hw + n * half,
            ];
            let side = if n.y < -0.1 || (n.y.abs() <= 0.1 && n.x < 0.0) {
                -n
            } else {
                n
            };
            Some(Shown {
                pen: Pen::Symbol,
                ring,
                mark: vec![],
                crossed: true,
                anchor: mid,
                label: c.label(),
                home: side * 8.0 + c.dir * 6.0,
            })
        }
        Through::Slab | Through::Ceiling | Through::Roof => {
            // in its own floor: cut, crossed; in what is over the
            // storey: above the cut
            let own_floor = c.through == Through::Slab && c.host_level == level;
            let overhead = match c.through {
                Through::Slab => Some(c.host_level) == above,
                Through::Ceiling => c.host_level == level,
                // the roof plan shows where it comes out
                Through::Roof | Through::Wall | Through::Footing => false,
            };
            if !own_floor && !overhead {
                return None;
            }
            let pen = if own_floor {
                Pen::Symbol
            } else {
                Pen::Overhead
            };
            let mut label = c.label();
            match (overhead, c.through) {
                (true, Through::Ceiling) => label.push_str(" (podhľad)"),
                (true, _) => label.push_str(" (strop)"),
                _ => {}
            }
            Some(Shown {
                pen,
                ring: c.outline(),
                mark: c.pen().slab_mark(c.at.truncate()),
                crossed: false,
                anchor: c.at.truncate(),
                label,
                home: DVec2::new(8.0, 8.0),
            })
        }
    }
}

/// Is `t` the label tag of crossing `c` (on its pipe, at its point)?
fn labels(t: &creabim_core::Tag, c: &Crossing, anchor: DVec2) -> bool {
    t.host == c.pipe && t.end.is_some_and(|e| e.distance(anchor) < 0.05)
}

/// A penetration's label tag: on the pipe, its `end` where the
/// penetration is in plan (so a pipe through several walls has one each).
pub fn is_label_tag(model: &Model, t: &creabim_core::Tag) -> bool {
    t.end.is_some()
        && matches!(
            model.get(t.host).map(|h| &h.kind),
            Some(ElementKind::Pipe(_))
        )
}

/// The floor plans the penetrations are taken over into: the architect's
/// and the structural engineer's, with their cut.
fn takeover_plans(model: &Model) -> Vec<(ElementId, ElementId, f64, bool, f64)> {
    use creabim_core::viewmodes::DisplayMode;
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::View(v) => match v.kind {
                creabim_core::ViewKind::Plan { level, cut_height }
                    if v.callout.is_none()
                        && v.graphics.range.is_storey()
                        && !v.graphics.range.is_site()
                        && !v.ceiling_plan
                        && DisplayMode::of(v) != DisplayMode::Services =>
                {
                    Some((e.id, level, cut_height, v.structural, v.scale / 1000.0))
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// The centres of the penetrations `view` shows, each with the pipe that
/// makes it: a dimension snaps to them and, kept on the pipe, follows the
/// penetration (George 2026-11-25).
pub fn centres(model: &Model, view: &creabim_core::View) -> Vec<(ElementId, DVec2)> {
    use creabim_core::viewmodes::DisplayMode;
    let creabim_core::ViewKind::Plan { level, cut_height } = view.kind else {
        return vec![];
    };
    if view.callout.is_some()
        || view.graphics.range.from_above
        || view.graphics.range.is_site()
        || view.ceiling_plan
        || DisplayMode::of(view) == DisplayMode::Services
    {
        return vec![];
    }
    crossings(model)
        .iter()
        .filter_map(|c| {
            Some((
                c.pipe,
                shown(model, c, level, cut_height, view.structural)?.anchor,
            ))
        })
        .collect()
}

/// The label tags the architect's and structural plans lack for the
/// penetrations they show (George 2026-11-25: dragged with the mouse, the
/// leader staying on the penetration), and those left over from
/// penetrations no longer there.
pub fn label_tags(model: &Model) -> (Vec<creabim_core::Element>, Vec<ElementId>) {
    let plans = takeover_plans(model);
    if plans.is_empty() {
        return (vec![], vec![]);
    }
    let all = crossings(model);
    let tags: Vec<(ElementId, &creabim_core::Tag)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Tag(t) if is_label_tag(model, t) => Some((e.id, t)),
            _ => None,
        })
        .collect();
    let mut add = vec![];
    let mut used = std::collections::HashSet::new();
    for (view, level, cut, structural, mm) in &plans {
        let here: Vec<(&Crossing, Shown)> = all
            .iter()
            .filter_map(|c| Some((c, shown(model, c, *level, *cut, *structural)?)))
            .collect();
        let homes = spread(&here.iter().map(|(_, s)| s).collect::<Vec<_>>(), *mm);
        for ((c, s), home) in here.into_iter().zip(homes) {
            match tags
                .iter()
                .find(|(_, t)| t.view == *view && labels(t, c, s.anchor))
            {
                Some((id, _)) => {
                    used.insert(*id);
                }
                None => {
                    let mut t = creabim_core::Tag::new(*view, c.pipe, home * *mm);
                    t.end = Some(s.anchor);
                    add.push(creabim_core::Element::new(
                        "Penetration label",
                        ElementKind::Tag(t),
                    ));
                }
            }
        }
    }
    let views: Vec<ElementId> = plans.iter().map(|p| p.0).collect();
    let stale = tags
        .iter()
        .filter(|(id, t)| views.contains(&t.view) && !used.contains(id))
        .map(|(id, _)| *id)
        .collect();
    (add, stale)
}

/// Where the labels of the penetrations `shown` in one plan sit by
/// themselves, paper mm from each one's middle: where it would sit, moved
/// up a line at a time while it would lie on a label placed before it
/// (two pipes through a ceiling side by side wrote one label over the
/// other).
fn spread(shown: &[&Shown], mm: f64) -> Vec<DVec2> {
    const LINE: f64 = 3.5;
    let mut placed: Vec<(DVec2, f64)> = vec![];
    let mut out = vec![];
    for s in shown {
        let w = crate::paper::text_width(&s.label, SIZE);
        let mut home = s.home;
        for _ in 0..20 {
            let at = s.anchor / mm + home;
            let hit = placed.iter().any(|(p, pw)| {
                (p.y - at.y).abs() < LINE - 1e-6 && (p.x - at.x).abs() < (pw + w) / 2.0
            });
            if !hit {
                break;
            }
            home.y += LINE;
        }
        placed.push((s.anchor / mm + home, w));
        out.push(home);
    }
    out
}

/// The trades' penetrations in floor plan `view` of `level` cut at
/// `cut_height`, drawn as the Prestup tool draws its own, at the paper
/// size of a drawing of `mm` metres per paper millimetre: through the
/// walls the plan cuts (crossed where the cut passes it, dashed and dotted
/// above, dashed below), through the floor (crossed) and through the slab
/// or suspended ceiling over the storey (dash and two dots, "(strop)" or
/// "(podhľad)"). Each label sits on a leader to its penetration, where its
/// tag was dragged to. A structural plan shows only what passes
/// load-bearing walls and slabs.
pub fn plan_items(
    model: &Model,
    view: ElementId,
    level: ElementId,
    cut_height: f64,
    mm: f64,
    structural: bool,
) -> Vec<PlanItem> {
    let tags: Vec<(ElementId, &creabim_core::Tag)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Tag(t) if t.view == view && is_label_tag(model, t) => Some((e.id, t)),
            _ => None,
        })
        .collect();
    let mut out = vec![];
    let all: Vec<(Crossing, Shown)> = crossings(model)
        .into_iter()
        .filter_map(|c| {
            let s = shown(model, &c, level, cut_height, structural)?;
            Some((c, s))
        })
        .collect();
    let homes = spread(&all.iter().map(|(_, s)| s).collect::<Vec<_>>(), mm);
    for ((c, s), home) in all.into_iter().zip(homes) {
        if s.crossed {
            out.extend(crate::plan::hole_marks(c.host, &s.ring, s.pen));
        } else {
            out.push(PlanItem::Polygon {
                id: c.host,
                pen: s.pen,
                points: s.ring.clone(),
            });
        }
        for w in s.mark.windows(2) {
            out.push(PlanItem::Line {
                id: c.host,
                pen: s.pen,
                a: w[0],
                b: w[1],
            });
        }
        // its tag, where it was dragged; none yet, or left where it was
        // made: where it will be made, clear of its neighbours' labels
        let (id, offset) = tags.iter().find(|(_, t)| labels(t, &c, s.anchor)).map_or(
            (c.host, home * mm),
            |(id, t)| {
                if t.offset.distance(s.home * mm) < 1e-6 {
                    (*id, home * mm)
                } else {
                    (*id, t.offset)
                }
            },
        );
        out.push(PlanItem::Tag {
            id,
            anchor: s.anchor,
            at: s.anchor + offset,
            elbow: None,
            text: s.label,
            round: false,
            // the text alone, as the label it was, its leader to the hole
            look: crate::annotation::TextLook {
                size: SIZE,
                shape: creabim_core::annotation::TagShape::TextOnly,
                ..Default::default()
            },
        });
    }
    out
}

/// The holes the trades' pipes make in the suspended ceilings of `level`,
/// in its ceiling plan (looking up at them: cut, crossed) with their
/// labels.
pub fn ceiling_plan_items(model: &Model, level: ElementId, mm: f64) -> Vec<PlanItem> {
    let mut out = vec![];
    for c in crossings(model) {
        if c.host_level != level || !matches!(c.through, Through::Ceiling | Through::Slab) {
            continue;
        }
        if c.through == Through::Slab && level_above(model, level) != Some(c.host_level) {
            // a slab of this level is its floor, not over it
            continue;
        }
        let ring = c.outline();
        out.extend(crate::plan::hole_marks(c.host, &ring, Pen::Symbol));
        out.push(beside(c.host, &ring, c.label(), mm));
    }
    out
}

/// The trades' pipes coming out through the roofs, in a plan from above
/// (the roof plan): the pipe's outline where it stands out of the roof and
/// "VZT Ø160 – vyvedenie nad strechu", or the hood on it and its name;
/// of the pipes `keep` takes.
pub fn roof_items(model: &Model, mm: f64, keep: impl Fn(ElementId) -> bool) -> Vec<PlanItem> {
    let mut out = vec![];
    for c in crossings(model) {
        if c.through != Through::Roof || !keep(c.pipe) {
            continue;
        }
        let Some(ElementKind::Pipe(p)) = model.get(c.pipe).map(|e| &e.kind) else {
            continue;
        };
        let centre = c.at.truncate();
        let (round, size, _) = hole_of(p);
        let shown = Penetration {
            round,
            size: Some(size),
            ..Default::default()
        };
        let ring = shown.slab_outline(centre);
        let at = out.len();
        out.push(PlanItem::Polygon {
            id: c.host,
            pen: Pen::Projection,
            points: ring.clone(),
        });
        // the hood or vent head on it, as seen from above, and named
        // (George 2026-12-05: the exhaust hood in the ASR and ZTI roofs)
        let outlet = roof_outlet(model, &c, size);
        let mut around = ring.clone();
        if let Some(v) = outlet {
            // under the roof's id, as the hole: the architect's plans
            // draw no valves
            if let Some(body) = outlet_outline(model, v) {
                around.extend(body.iter().copied());
                // the hole under it hidden
                if let PlanItem::Polygon { pen, .. } = &mut out[at] {
                    *pen = Pen::Hidden;
                }
                out.push(PlanItem::Polygon {
                    id: c.host,
                    pen: Pen::Projection,
                    points: body,
                });
            }
        }
        let what = roof_label(&c, outlet);
        out.push(beside(c.host, &around, what, mm));
    }
    out
}

/// The hood or vent head on the pipe of the roof crossing `c` (on this
/// pipe or on the next one up, over the hole `size` wide).
fn roof_outlet<'a>(
    model: &'a Model,
    c: &Crossing,
    size: [f64; 2],
) -> Option<&'a creabim_core::mep::Valve> {
    let centre = c.at.truncate();
    model.iter().find_map(|e| match &e.kind {
        ElementKind::Valve(v) if creabim_core::viewmodes::is_outside_outlet(&v.kind) => {
            let host = v.host(model)?;
            let z = model.level(host.level).map_or(0.0, |l| l.elevation);
            let at = v.at(host) + DVec3::Z * z;
            (v.pipe == c.pipe
                || (at.truncate().distance(centre) < size[0].max(size[1]) && at.z > c.at.z))
                .then_some(v)
        }
        _ => None,
    })
}

/// The label of a pipe out through the roof, as the roof plan writes
/// it: "ZTI Ø100 – odvetrávacia hlavica", "VZT Ø160 – vyvedenie nad
/// strechu".
fn roof_label(c: &Crossing, outlet: Option<&creabim_core::mep::Valve>) -> String {
    let mut what = match outlet {
        Some(v) => match v.kind.as_str() {
            "hlavica" => "odvetrávacia hlavica".to_string(),
            _ => v
                .product
                .as_deref()
                .and_then(creabim_services::extractfans::valve)
                .map_or("výfuková hlavica".to_string(), |a| a.title()),
        },
        None => "vyvedenie nad strechu".to_string(),
    };
    // a product's name has its size already
    if !what.contains(c.pipe_size.trim_start_matches('Ø')) {
        what = format!("{} – {what}", c.pipe_size);
    }
    format!("{} {what}", c.code)
}

/// A pipe out through a roof, for the roof's notes under the table of
/// sheet-metal items (George 2026-12-14, his sample's "O.K. Odvetranie
/// kanalizačnej stúpačky 500 mm nad strechu"): its label as the roof
/// plan writes it, what it vents, its head's name, and how far the pipe
/// stands out over the roof's top, m.
#[derive(Clone, Debug, PartialEq)]
pub struct RoofVent {
    pub pipe: ElementId,
    pub label: String,
    /// "Odvetranie kanalizačnej stúpačky", or the duct's own name
    /// ("Odvetranie 1.07+1.08+1.12").
    pub purpose: String,
    /// The vent head on it as its product is named ("HL810").
    pub head: Option<String>,
    /// The pipe's top over the roof's covering where it comes out, m.
    pub over_roof: f64,
}

/// Every pipe out through a roof, in the model's order.
pub fn roof_vents(model: &Model) -> Vec<RoofVent> {
    let mut out = vec![];
    for c in crossings(model) {
        if c.through != Through::Roof {
            continue;
        }
        let Some(pe) = model.get(c.pipe) else {
            continue;
        };
        let ElementKind::Pipe(p) = &pe.kind else {
            continue;
        };
        let (_, size, _) = hole_of(p);
        let outlet = roof_outlet(model, &c, size);
        let z = model.level(p.level).map_or(0.0, |l| l.elevation);
        let top = p.start.z.max(p.end.z) + z;
        let roof = creabim_core::roofmetal::roof_top_at(model, c.at.truncate()).unwrap_or(c.at.z);
        let purpose = match p.kind() {
            creabim_core::mep::SystemKind::Sanitary => {
                "Odvetranie kanalizačnej stúpačky".to_string()
            }
            _ => pe
                .name
                .split(" – ")
                .next()
                .unwrap_or(&pe.name)
                .trim()
                .to_string(),
        };
        out.push(RoofVent {
            pipe: c.pipe,
            label: roof_label(&c, outlet),
            purpose,
            // a vent head's product (a hood is named by its product
            // already)
            head: outlet
                .filter(|v| v.kind == "hlavica")
                .and_then(|v| v.product.clone()),
            over_roof: top - roof,
        });
    }
    out
}

/// An outlet's body (a duct's hood) as seen from above: the outline of
/// its turned rings; none for an outlet with no body of its own.
fn outlet_outline(model: &Model, v: &creabim_core::mep::Valve) -> Option<Vec<DVec2>> {
    let (rings, d) = crate::valves::air_body(model, v)?;
    let d = d.try_normalize()?;
    let side = d.any_orthonormal_vector();
    let up = d.cross(side);
    let pts: Vec<DVec2> = rings
        .iter()
        .flat_map(|&(c, r)| {
            (0..48).map(move |i| {
                let t = i as f64 / 48.0 * std::f64::consts::TAU;
                (c + (side * t.cos() + up * t.sin()) * r).truncate()
            })
        })
        .collect();
    let hull = crate::ductsection::hull(pts);
    (hull.len() >= 3).then_some(hull)
}

/// The trades' penetrations a section from `start` to `end` cuts, in the
/// section's own coordinates (along the line from `start`, height), drawn
/// as holes: outlined and crossed where the cut plane passes through them,
/// each with its label beside it, at the paper size of a drawing of `mm`
/// metres per paper millimetre (George 2026-11-27: penetrations of the
/// bigger pipes correctly drawn in ASR, and in STA). A structural section
/// shows only what passes load-bearing walls and slabs.
pub fn section_items(
    model: &Model,
    start: DVec2,
    end: DVec2,
    mm: f64,
    structural: bool,
) -> Vec<PlanItem> {
    let mut out = vec![];
    let len = start.distance(end);
    if len < 1e-6 {
        return out;
    }
    let u = (end - start) / len;
    let n = u.perp();
    for c in crossings(model) {
        if structural && !c.bearing {
            continue;
        }
        let q = c.at.truncate();
        let along = (q - start).dot(u);
        let off = (q - start).dot(n);
        if along < -1e-6 || along > len + 1e-6 {
            continue;
        }
        // the hole's footprint in plan about its middle: two half axes
        let (ax, ay, lo, hi) = match c.through {
            Through::Wall => {
                let Some(ElementKind::Wall(w)) = model.get(c.host).map(|h| &h.kind) else {
                    continue;
                };
                (
                    c.dir * c.size[0] / 2.0,
                    c.dir.perp() * w.thickness / 2.0,
                    c.at.z - c.size[1] / 2.0,
                    c.at.z + c.size[1] / 2.0,
                )
            }
            through => {
                let (lo, hi) = match (through, model.get(c.host).map(|h| &h.kind)) {
                    (Through::Slab, Some(ElementKind::Slab(s))) => {
                        (c.at.z - s.thickness / 2.0, c.at.z + s.thickness / 2.0)
                    }
                    (Through::Ceiling, Some(ElementKind::Ceiling(x))) => x.span(model),
                    (Through::Roof, Some(ElementKind::Roof(r))) => (
                        c.at.z - r.vertical_thickness() / 2.0,
                        c.at.z + r.vertical_thickness() / 2.0,
                    ),
                    _ => continue,
                };
                if c.round {
                    // a round hole cut by the plane: the chord at its offset
                    let r = c.size[0] / 2.0;
                    if off.abs() > r {
                        continue;
                    }
                    let h = (r * r - off * off).sqrt();
                    (u * h, n * 1e-9, lo, hi)
                } else {
                    (
                        DVec2::X * c.size[0] / 2.0,
                        DVec2::Y * c.size[1] / 2.0,
                        lo,
                        hi,
                    )
                }
            }
        };
        // the plane passes through it, and how wide it is along the cut
        let reach_n = ax.dot(n).abs() + ay.dot(n).abs();
        if off.abs() > reach_n + 1e-6 && reach_n > 1e-6 {
            continue;
        }
        let half = ax.dot(u).abs() + ay.dot(u).abs();
        if half < 1e-4 || hi - lo < 1e-4 {
            continue;
        }
        let ring = vec![
            DVec2::new(along - half, lo),
            DVec2::new(along + half, lo),
            DVec2::new(along + half, hi),
            DVec2::new(along - half, hi),
        ];
        out.extend(crate::plan::hole_marks(c.host, &ring, Pen::Symbol));
        out.push(beside(c.host, &ring, c.label(), mm));
    }
    out
}

/// The take-off's lines for the penetrations (George: a take-off lists
/// all there is to price): every trade's penetration the drawings take
/// over (through walls and slabs from DN 80, through suspended ceilings
/// and roofs all), and those drawn by hand with the Prestup tool, a line
/// a hole, listed by what it passes, that construction's thickness and
/// the hole's size: "Prestup nosnou stenou hr. 300 mm – Ø240 (VZT)".
pub fn takeoff_lines(model: &Model) -> Vec<creabim_core::takeoff::Line> {
    use creabim_core::takeoff::{Line, Quantity};
    use creabim_core::words::tr;
    let mm = |v: f64| format!("{}", (v * 1000.0).round() as i64);
    let size = |round: bool, s: [f64; 2]| {
        if round {
            format!("Ø{}", mm(s[0]))
        } else {
            format!("{} × {}", mm(s[0]), mm(s[1]))
        }
    };
    let area = |round: bool, s: [f64; 2]| {
        if round {
            std::f64::consts::PI * s[0] * s[0] / 4.0
        } else {
            s[0] * s[1]
        }
    };
    let rules = creabim_core::masonry::rules(model);
    let wall_text = |w: &creabim_core::Wall, s: String| {
        let key = if creabim_core::masonry::is_bearing(model, w, &rules) {
            "Penetration through a load-bearing wall th. {t} mm – {s}"
        } else {
            "Penetration through a wall th. {t} mm – {s}"
        };
        tr(key).replace("{t}", &mm(w.thickness)).replace("{s}", &s)
    };
    let line = |element, level, text: String, round: bool, s: [f64; 2], deep: f64| Line {
        element,
        category: "Penetrations",
        level: Some(level),
        material: None,
        layer: None,
        thickness: deep,
        quantity: Quantity {
            area: area(round, s),
            length: deep,
            count: 1,
            ..Default::default()
        },
        perimeter: 0.0,
        label: Some(text),
    };
    let mut out = vec![];
    for c in crossings(model) {
        let s = format!("{} ({})", size(c.round, c.size), c.code);
        let host = model.get(c.host).map(|h| &h.kind);
        let (text, deep) = match (c.through, host) {
            (Through::Wall, Some(ElementKind::Wall(w))) => (wall_text(w, s), w.thickness),
            (Through::Slab, Some(ElementKind::Slab(x))) => (
                tr("Penetration through a slab th. {t} mm – {s}")
                    .replace("{t}", &mm(x.thickness))
                    .replace("{s}", &s),
                x.thickness,
            ),
            (Through::Ceiling, Some(ElementKind::Ceiling(x))) => {
                let (lo, hi) = x.span(model);
                (
                    tr("Penetration through a suspended ceiling th. {t} mm – {s}")
                        .replace("{t}", &mm(hi - lo))
                        .replace("{s}", &s),
                    hi - lo,
                )
            }
            (Through::Roof, Some(ElementKind::Roof(r))) => (
                tr("Penetration through the roof th. {t} mm – {s}")
                    .replace("{t}", &mm(r.vertical_thickness()))
                    .replace("{s}", &s),
                r.vertical_thickness(),
            ),
            _ => continue,
        };
        out.push(line(c.host, c.host_level, text, c.round, c.size, deep));
    }
    // drawn by hand
    for e in model.iter() {
        match &e.kind {
            ElementKind::Opening(o) if o.is_penetration() => {
                let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
                    continue;
                };
                let round = o.penetration.as_ref().is_some_and(|p| p.round);
                let s = [o.width, o.height];
                out.push(line(
                    e.id,
                    w.level,
                    wall_text(w, size(round, s)),
                    round,
                    s,
                    w.thickness,
                ));
            }
            ElementKind::Shaft(sh) if sh.penetration.is_some() => {
                let p = sh.penetration.as_ref().unwrap();
                let (lo, hi) = sh.boundary.iter().fold(
                    (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                    |(a, b), q| (a.min(*q), b.max(*q)),
                );
                let s = p.size.unwrap_or([hi.x - lo.x, hi.y - lo.y]);
                out.push(line(
                    e.id,
                    sh.level,
                    tr("Penetration through a slab – {s}").replace("{s}", &size(p.round, s)),
                    p.round,
                    s,
                    0.0,
                ));
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::mep::Pipe;
    use creabim_core::{Ceiling, Element, Level, Wall};

    fn duct(level: ElementId, a: DVec3, b: DVec3) -> Element {
        Element::new(
            "duct",
            ElementKind::Pipe(Pipe {
                level,
                system: "VZO".into(),
                start: a,
                end: b,
                pipe_type: "VZK".into(),
                nominal_mm: 160.0,
                outer_mm: 160.0,
                inner_mm: 160.0,
                height_mm: None,
                insulation_mm: 30.0,
                insulation_set: true,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        )
    }

    #[test]
    fn the_water_service_pipe_through_a_strip_footing_goes_in_a_sleeve() {
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        // a strip 600 wide, its top 0,5 under the floor, 1 m deep
        let mut f = creabim_core::Footing::strip(l, DVec2::new(2.0, -3.0), DVec2::new(2.0, 3.0));
        f.thickness = 1.0;
        f.below = 0.5;
        let footing = Element::new("f", ElementKind::Footing(f));
        let pipe = Element::new(
            "service",
            ElementKind::Pipe(Pipe {
                level: l,
                system: "SV".into(),
                start: DVec3::new(-3.0, 0.0, -1.0),
                end: DVec3::new(4.0, 0.0, -1.0),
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
        creabim_core::Transaction::new("t")
            .insert(lv)
            .insert(footing)
            .insert(pipe)
            .apply(&mut m)
            .unwrap();
        let c = crossings(&m);
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].through, Through::Footing);
        // D32 with 20 mm clearance: a Ø60 hole, its bottom at -1 030
        assert_eq!(c[0].label(), "P Ø60 ZTI sp. -1 030 chránička");
        // in the foundation plan, cut through the footings, only
        let texts = |cut| {
            plan_items(&m, ElementId::new(), l, cut, 0.05, true)
                .into_iter()
                .filter_map(|i| match i {
                    PlanItem::Tag { text, .. } => Some(text),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(texts(-1.0), ["P Ø60 ZTI sp. -1 030 chránička"]);
        assert!(texts(1.2).is_empty());
    }

    #[test]
    fn a_duct_through_a_wall_and_a_suspended_ceiling_is_marked_in_the_plan() {
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let mut w = Wall::new(l, DVec2::new(2.0, -2.0), DVec2::new(2.0, 2.0), 0.3, 3.0);
        w.bearing = Some(true);
        let wall = Element::new("w", ElementKind::Wall(w));
        let ceiling = Element::new(
            "c",
            ElementKind::Ceiling(Ceiling {
                level: l,
                boundary: vec![
                    DVec2::new(-5.0, -5.0),
                    DVec2::new(5.0, -5.0),
                    DVec2::new(5.0, 5.0),
                    DVec2::new(-5.0, 5.0),
                ],
                room: None,
                height: 2.6,
                thickness: 0.1,
                material: None,
                grid: 0.0,
                assembly: None,
                roof_space: None,
            }),
        );
        // up through the ceiling, across through the wall
        creabim_core::Transaction::new("t")
            .insert(lv)
            .insert(wall)
            .insert(ceiling)
            .insert(duct(
                l,
                DVec3::new(0.0, 0.0, 2.4),
                DVec3::new(0.0, 0.0, 2.8),
            ))
            .insert(duct(
                l,
                DVec3::new(0.0, 0.0, 2.4),
                DVec3::new(4.0, 0.0, 2.4),
            ))
            .apply(&mut m)
            .unwrap();
        let c = crossings(&m);
        assert_eq!(c.len(), 2, "{c:?}");
        let wall = c.iter().find(|c| c.through == Through::Wall).unwrap();
        // Ø160 with 30 mm insulation and 20 mm clearance: a Ø240 hole,
        // its bottom at 2 280
        assert_eq!(wall.size, [0.24, 0.24]);
        assert_eq!(wall.label(), "P Ø240 VZT sp. 2 280");
        let items = plan_items(&m, ElementId::new(), l, 1.2, 0.05, false);
        let texts: Vec<_> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. }
                | PlanItem::Label { text, .. }
                | PlanItem::Tag { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.contains(&"P Ø240 VZT (podhľad)".to_string()),
            "{texts:?}"
        );
        assert!(
            texts.contains(&"P Ø240 VZT sp. 2 280".to_string()),
            "{texts:?}"
        );
        // each listed in the take-off by what it passes and its size
        let lines = takeoff_lines(&m);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|l| l.category == "Penetrations"
            && l.quantity.count == 1
            && l.label
                .as_deref()
                .is_some_and(|t| t.ends_with("– Ø240 (VZT)"))));
        // the two labels near each other don't lie on one another
        let tags: Vec<DVec2> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Tag { at, .. } => Some(*at),
                _ => None,
            })
            .collect();
        assert_eq!(tags.len(), 2);
        assert!(
            (tags[0].y - tags[1].y).abs() >= 3.5 * 0.05 - 1e-9
                || (tags[0].x - tags[1].x).abs() > 0.5,
            "{tags:?}"
        );
        // a structural plan: the load-bearing wall's hole, never the
        // suspended ceiling's
        let st: Vec<_> = plan_items(&m, ElementId::new(), l, 1.2, 0.05, true)
            .into_iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. }
                | PlanItem::Label { text, .. }
                | PlanItem::Tag { text, .. } => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(st, vec!["P Ø240 VZT sp. 2 280".to_string()]);
        // each label's leader ends on its penetration: the wall's on the
        // wall's axis where the duct crosses it, the ceiling's on the duct
        let anchors: Vec<DVec2> = items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Tag { anchor, .. } => Some(*anchor),
                _ => None,
            })
            .collect();
        assert_eq!(anchors.len(), 2, "{anchors:?}");
        assert!(anchors
            .iter()
            .any(|a| a.distance(DVec2::new(2.0, 0.0)) < 1e-9));
        assert!(anchors.iter().any(|a| a.distance(DVec2::ZERO) < 1e-9));
        // a dimension snapped to a penetration's centre is kept on its
        // pipe and follows it
        let view = creabim_core::View::plan(l);
        let centres = centres(&m, &view);
        assert_eq!(centres.len(), 2, "{centres:?}");
        let (pipe, at) = *centres
            .iter()
            .find(|(_, a)| a.distance(DVec2::ZERO) < 1e-9)
            .unwrap();
        let hp = crate::annotate::attach(&m, &view, Some(pipe), at);
        assert_eq!(hp.host, Some(pipe));
        let before = m.get(pipe).unwrap().clone();
        let mut moved = before.clone();
        if let ElementKind::Pipe(p) = &mut moved.kind {
            p.start.x += 0.5;
            p.end.x += 0.5;
        }
        creabim_core::Transaction::new("move")
            .replace(before, moved)
            .apply(&mut m)
            .unwrap();
        let q = crate::annotate::resolve(&m, &view, &hp).unwrap();
        assert!(q.distance(DVec2::new(0.5, 0.0)) < 1e-9, "{q}");
    }
}
