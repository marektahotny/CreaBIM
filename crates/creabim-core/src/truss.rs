//! Prefabricated roof trusses (priehradové väzníky, George 2026-12-06:
//! "nedávajú mi teraz od väzníkov reakcie"): trusses with nail plates
//! whose maker no longer gives the support reactions, so the project
//! works them out itself. George draws them most often with a straight
//! bottom chord running out to the roof's edge, past the outer walls.
//!
//! A truss is a [`crate::Beam`] whose [`crate::framing::Framing`] has the
//! role [`crate::framing::Role::Truss`] and a [`Truss`]: the beam is its
//! bottom chord, start to end along the truss in plan, its top the
//! chord's top; the top chords follow the underside of the roof over it,
//! and the webs are laid out between them (an approximate layout: the
//! maker's own design replaces it).
//!
//! What it stands on is found in the model: the bearing walls, beams and
//! columns its bottom chord crosses at its height, and a girder truss an
//! end of it hangs on ([`supports`]).

use crate::{Element, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// What a truss is in the roof.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrussKind {
    /// An ordinary truss across the roof.
    #[default]
    Common,
    /// A girder (nosný väzník): carries the jack trusses hung on it,
    /// often of two or three plies.
    Girder,
    /// A jack truss (pultový / krátky väzník): from the eaves to a girder.
    Jack,
    /// A hip truss (nárožný väzník, the makers' R): along a hip from its
    /// eaves corner onto the girder; the corner jacks hang on it.
    Hip,
}

impl TrussKind {
    pub const ALL: [TrussKind; 4] = [
        TrussKind::Common,
        TrussKind::Girder,
        TrussKind::Jack,
        TrussKind::Hip,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TrussKind::Common => "Common truss",
            TrussKind::Girder => "Girder truss",
            TrussKind::Jack => "Jack truss",
            TrussKind::Hip => "Hip truss",
        }
    }
}

/// A prefabricated truss's own data, besides its bottom chord's section
/// ([`crate::framing::Framing::section`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Truss {
    pub kind: TrussKind,
    /// Plies nailed together (a girder 2× or 3×).
    pub plies: u8,
    /// The top chord's section, "50/150" (b/h, mm); empty: the bottom
    /// chord's.
    pub top: String,
    /// The webs' section, "50/100".
    pub web: String,
    /// The maker's weight of one truss, kg; none: worked out from the
    /// members drawn and the timber's unit weight.
    pub mass: Option<f64>,
    /// Bearing walls under it between its outermost supports count as
    /// supports (the maker designs it on them).
    pub inner_supports: bool,
    /// The panel length the webs are laid out at, m.
    pub panel: f64,
    /// The roof whose underside its top chords follow; none: the roof
    /// over its middle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof: Option<ElementId>,
    /// Its members as set by hand, no longer laid out under the roof
    /// (George 2026-12-21); none: laid out by the program.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<Vec<OwnMember>>,
}

/// A member of a truss set by hand: its axis from `a` to `b`, each (m
/// along the truss from its start, m over its bottom chord's underside),
/// and the section of one ply, m.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OwnMember {
    pub a: DVec2,
    pub b: DVec2,
    pub width: f64,
    pub height: f64,
    pub chord: bool,
}

impl OwnMember {
    pub fn length(&self) -> f64 {
        self.a.distance(self.b)
    }

    /// Its section as typed, "45/75".
    pub fn section(&self) -> String {
        format!("{:.0}/{:.0}", self.width * 1000.0, self.height * 1000.0)
    }
}

/// How near a dragged node comes to another node or to a chord's face to
/// go onto it, m.
const NODE_SNAP: f64 = 0.04;

impl Truss {
    /// The nodes of its own members: each place an end of one or more of
    /// them is, once.
    pub fn nodes(&self) -> Vec<DVec2> {
        let mut out: Vec<DVec2> = vec![];
        for p in self.own.iter().flatten().flat_map(|m| [m.a, m.b]) {
            if out.iter().all(|q| q.distance(p) > 1e-6) {
                out.push(p);
            }
        }
        out
    }

    /// Node `i` of [`nodes`](Self::nodes) moved to `to` with every member
    /// ending there. A web's end goes onto a node or a chord's face near
    /// it. Members it would leave without a length are taken away.
    pub fn move_node(&mut self, i: usize, to: DVec2) {
        let Some(at) = self.nodes().get(i).copied() else {
            return;
        };
        let Some(own) = &mut self.own else { return };
        let here = |p: DVec2| p.distance(at) <= 1e-6;
        let web = own.iter().all(|m| !m.chord || (!here(m.a) && !here(m.b)));
        let to = if web { onto(own, at, to) } else { to };
        for m in own.iter_mut() {
            if here(m.a) {
                m.a = to;
            }
            if here(m.b) {
                m.b = to;
            }
        }
        own.retain(|m| m.length() > 0.01);
    }

    /// A web added in the middle of the longest stretch between its nodes
    /// on the bottom chord, up to the chord over it.
    pub fn add_member(&mut self) {
        let web = wh(&self.web).unwrap_or((0.045, 0.075));
        let Some(own) = &mut self.own else { return };
        let Some(bottom) = own.iter().copied().find(|m| m.chord) else {
            own.push(OwnMember {
                a: DVec2::ZERO,
                b: DVec2::new(1.0, 0.0),
                width: web.0,
                height: web.1,
                chord: true,
            });
            return;
        };
        let foot = bottom.a.y.max(bottom.b.y) + bottom.height / 2.0;
        let (lo, hi) = (bottom.a.x.min(bottom.b.x), bottom.a.x.max(bottom.b.x));
        let mut xs = vec![lo, hi];
        xs.extend(
            own.iter()
                .filter(|m| !m.chord)
                .flat_map(|m| [m.a, m.b])
                .filter(|p| (p.y - foot).abs() < 0.01)
                .map(|p| p.x),
        );
        xs.sort_by(f64::total_cmp);
        let x = xs
            .windows(2)
            .max_by(|p, q| (p[1] - p[0]).total_cmp(&(q[1] - q[0])))
            .map_or((lo + hi) / 2.0, |w| (w[0] + w[1]) / 2.0);
        let top = own
            .iter()
            .filter(|m| m.chord)
            .filter_map(|m| face_at(m, x))
            .filter(|y| *y > foot + 0.05)
            .fold(foot + 0.5, f64::max);
        own.push(OwnMember {
            a: DVec2::new(x, foot),
            b: DVec2::new(x, top),
            width: web.0,
            height: web.1,
            chord: false,
        });
    }

    /// The members set by hand take the sections typed for the whole
    /// truss where they had the ones before: `now` and `was` are each the
    /// bottom chord's, the top chord's and the webs'.
    pub fn resize(&mut self, was: [(f64, f64); 3], now: [(f64, f64); 3]) {
        let first = self.own.iter().flatten().position(|m| m.chord);
        for (i, m) in self.own.iter_mut().flatten().enumerate() {
            let k = match (m.chord, Some(i) == first) {
                (true, true) => 0,
                (true, false) => 1,
                _ => 2,
            };
            let same = (m.width - was[k].0).abs() < 1e-6 && (m.height - was[k].1).abs() < 1e-6;
            if same && was[k] != now[k] {
                // the bottom chord's top stays where it is
                if k == 0 {
                    let by = DVec2::Y * (now[0].1 - was[0].1) / 2.0;
                    m.a -= by;
                    m.b -= by;
                }
                (m.width, m.height) = now[k];
            }
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let ok = |m: &OwnMember| {
            m.a.is_finite()
                && m.b.is_finite()
                && m.length() > 1e-6
                && (0.005..=1.0).contains(&m.width)
                && (0.005..=2.0).contains(&m.height)
        };
        if self.own.iter().flatten().all(ok) {
            Ok(())
        } else {
            Err("a truss member needs a length and a section".into())
        }
    }
}

/// The height of chord `m`'s underside at `x` along the truss.
fn face_at(m: &OwnMember, x: f64) -> Option<f64> {
    let d = m.b - m.a;
    if d.x.abs() < 1e-6 || x < m.a.x.min(m.b.x) - 1e-6 || x > m.a.x.max(m.b.x) + 1e-6 {
        return None;
    }
    let half = m.height / 2.0 * d.length() / d.x.abs();
    Some(m.a.y + d.y * (x - m.a.x) / d.x - half)
}

/// Where a web's end dragged from `at` to `to` lands: on a node near it,
/// else on the near face of a chord.
fn onto(own: &[OwnMember], at: DVec2, to: DVec2) -> DVec2 {
    let nodes = own
        .iter()
        .filter(|m| !m.chord)
        .flat_map(|m| [m.a, m.b])
        .filter(|p| p.distance(at) > 1e-6);
    if let Some(p) = nodes
        .filter(|p| p.distance(to) < NODE_SNAP)
        .min_by(|p, q| p.distance(to).total_cmp(&q.distance(to)))
    {
        return p;
    }
    let mut first = true;
    let mut best: Option<f64> = None;
    for m in own.iter().filter(|m| m.chord) {
        // the bottom chord is met on its top, the others from under
        let y = face_at(m, to.x).map(|y| if first { y + m.height } else { y });
        first = false;
        if let Some(y) = y.filter(|y| (y - to.y).abs() < NODE_SNAP + m.height / 2.0) {
            if best.is_none_or(|b| (y - to.y).abs() < (b - to.y).abs()) {
                best = Some(y);
            }
        }
    }
    best.map_or(to, |y| DVec2::new(to.x, y))
}

/// The members of truss `e` as they are laid out now, to be set by hand.
pub fn own_members(model: &Model, e: &Element) -> Option<Vec<OwnMember>> {
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    let plies = of(e)?.plies.max(1) as f64;
    let up = DVec2::Y * bearing(model, b);
    let g = geometry(model, e)?;
    (g.members.len() > 1).then(|| {
        g.members
            .iter()
            .map(|m| OwnMember {
                a: m.a - up,
                b: m.b - up,
                width: m.width / plies,
                height: m.height,
                chord: m.chord,
            })
            .collect()
    })
}

/// Truss `b` with its members set by hand, its start or its bottom
/// chord's underside moved from where it was in `was`: the members stay
/// in place.
pub fn hold_members(was: &crate::Beam, b: &mut crate::Beam) {
    let d = (b.end - b.start).normalize_or_zero();
    let by = DVec2::new((b.start - was.start).dot(d), was.depth - b.depth);
    let own = b
        .framing
        .as_mut()
        .and_then(|f| f.truss.as_mut())
        .and_then(|t| t.own.as_mut());
    for m in own.into_iter().flatten() {
        m.a -= by;
        m.b -= by;
    }
}

impl Default for Truss {
    fn default() -> Self {
        Self {
            kind: TrussKind::Common,
            plies: 1,
            top: String::new(),
            web: "45/75".into(),
            mass: None,
            inner_supports: true,
            panel: 2.0,
            roof: None,
            own: None,
        }
    }
}

/// The truss of `e`, if it is one.
pub fn of(e: &Element) -> Option<&Truss> {
    match &e.kind {
        ElementKind::Beam(b) => b
            .framing
            .as_ref()
            .filter(|f| f.role == crate::framing::Role::Truss)
            .and_then(|f| f.truss.as_ref()),
        _ => None,
    }
}

/// Is `e` a truss?
pub fn is_truss(e: &Element) -> bool {
    of(e).is_some()
}

/// What a truss stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportKind {
    Wall,
    Beam,
    Column,
    /// A girder truss it hangs on.
    Truss,
}

/// One support of a truss: the element and where along the truss, m
/// from its start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Support {
    pub id: ElementId,
    pub kind: SupportKind,
    pub t: f64,
    pub at: DVec2,
}

/// The underside of the bottom chord, absolute m.
pub fn bearing(model: &Model, b: &crate::Beam) -> f64 {
    b.top(model) - b.depth
}

/// Where segment a→b crosses segment p→q: the parameter along a→b, 0..1.
fn cross(a: DVec2, b: DVec2, p: DVec2, q: DVec2) -> Option<f64> {
    let (d, e) = (b - a, q - p);
    let den = d.perp_dot(e);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (p - a).perp_dot(e) / den;
    let s = (p - a).perp_dot(d) / den;
    ((-1e-6..=1.0 + 1e-6).contains(&t) && (-1e-6..=1.0 + 1e-6).contains(&s)).then_some(t)
}

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 < 1e-12 {
        return p.distance(a);
    }
    let t = ((p - a).dot(d) / l2).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

/// How far under the bottom chord a support's top may be (a wall plate
/// or a ring beam between), m.
pub const BEARING_GAP: f64 = 0.6;

/// What truss `e` stands on, along it from its start: the bearing walls
/// whose crown its bottom chord crosses (its outermost two only, unless
/// [`Truss::inner_supports`]), the beams and columns under it there, and
/// a girder truss an end of it reaches.
pub fn supports(model: &Model, e: &Element) -> Vec<Support> {
    let ElementKind::Beam(b) = &e.kind else {
        return vec![];
    };
    let Some(tr) = of(e) else { return vec![] };
    let (a, z) = (b.start, b.end);
    let len = a.distance(z);
    if len < 0.1 {
        return vec![];
    }
    let under = bearing(model, b);
    let fits = |top: f64| top <= under + 0.05 && top >= under - BEARING_GAP;
    let rules = model
        .project_info()
        .map(|(_, p)| (*p.masonry).clone())
        .unwrap_or_default();
    let mut out: Vec<Support> = vec![];
    for o in model.iter() {
        if o.id == e.id {
            continue;
        }
        match &o.kind {
            ElementKind::Wall(w) if w.curtain.is_none() => {
                if !crate::masonry::is_bearing(model, w, &rules) {
                    continue;
                }
                let top = crate::walls::base_z(model, w) + w.height;
                if !fits(top) {
                    continue;
                }
                // its ends reach out by half its thickness (a truss on the
                // corner of two walls)
                let d = (w.end - w.start).normalize_or_zero() * (w.thickness / 2.0);
                if let Some(t) = cross(a, z, w.start - d, w.end + d) {
                    out.push(Support {
                        id: o.id,
                        kind: SupportKind::Wall,
                        t: t * len,
                        at: a + (z - a) * t,
                    });
                }
            }
            ElementKind::Beam(ob) => {
                if ob.lintel.is_some()
                    || ob.piece.is_some()
                    || crate::structural::is_ring_beam(o)
                    || ob.framing.as_ref().is_some_and(|f| {
                        f.role != crate::framing::Role::Truss
                            && f.role != crate::framing::Role::SteelBeam
                    })
                {
                    continue;
                }
                if let Some(otr) = of(o) {
                    // a girder an end of this one hangs on
                    if otr.kind == TrussKind::Jack || tr.kind == TrussKind::Girder {
                        continue;
                    }
                    let od = (ob.end - ob.start).normalize_or_zero();
                    let d = (z - a) / len;
                    if od.perp_dot(d).abs() < 0.5 {
                        continue;
                    }
                    if (bearing(model, ob) - under).abs() > BEARING_GAP {
                        continue;
                    }
                    let reach = (ob.width / 2.0).max(0.3);
                    for (t, p) in [(0.0, a), (len, z)] {
                        if seg_dist(p, ob.start, ob.end) <= reach {
                            out.push(Support {
                                id: o.id,
                                kind: SupportKind::Truss,
                                t,
                                at: p,
                            });
                        }
                    }
                    continue;
                }
                if !fits(ob.top(model)) {
                    continue;
                }
                if let Some(t) = cross(a, z, ob.start, ob.end) {
                    out.push(Support {
                        id: o.id,
                        kind: SupportKind::Beam,
                        t: t * len,
                        at: a + (z - a) * t,
                    });
                }
            }
            // not an insulation board round a column or in a wall's core
            ElementKind::Column(c)
                if c.piece.is_none() && !c.in_wall.as_ref().is_some_and(|w| w.of.is_some()) =>
            {
                let (_, top) = c.span(model);
                if !fits(top) {
                    continue;
                }
                let r = c
                    .outline()
                    .iter()
                    .map(|p| p.distance(c.position))
                    .fold(0.0, f64::max);
                if seg_dist(c.position, a, z) <= r.max(0.05) {
                    let t = ((c.position - a).dot(z - a) / (len * len)).clamp(0.0, 1.0);
                    out.push(Support {
                        id: o.id,
                        kind: SupportKind::Column,
                        t: t * len,
                        at: a + (z - a) * t,
                    });
                }
            }
            _ => {}
        }
    }
    out.sort_by(|x, y| x.t.total_cmp(&y.t));
    // one support where two meet (a wall and the column in it)
    let mut kept: Vec<Support> = vec![];
    for s in out {
        match kept.last() {
            Some(l) if (s.t - l.t).abs() < 0.1 => {}
            _ => kept.push(s),
        }
    }
    if !tr.inner_supports && kept.len() > 2 {
        let (f, l) = (kept[0], kept[kept.len() - 1]);
        kept = vec![f, l];
    }
    kept
}

/// The roof over truss `e`: its own, else the one whose eaves hold its
/// middle.
pub fn roof_of(model: &Model, e: &Element) -> Option<ElementId> {
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    if let Some(r) = of(e).and_then(|t| t.roof) {
        if model.get(r).is_some() {
            return Some(r);
        }
    }
    let mid = (b.start + b.end) / 2.0;
    model.iter().find_map(|o| match &o.kind {
        ElementKind::Roof(r) if crate::polygon::contains(&r.eave_outline(), mid) => Some(o.id),
        _ => None,
    })
}

/// One member of a truss in its plane: from `a` to `b`, each (m along the
/// truss from its start, absolute height of the member's axis).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub a: DVec2,
    pub b: DVec2,
    /// Section width (all plies) and height, m.
    pub width: f64,
    pub height: f64,
    pub chord: bool,
}

impl Member {
    pub fn length(&self) -> f64 {
        self.a.distance(self.b)
    }
}

/// A truss laid out: its members in its plane and what to tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
    /// The start in plan and the direction along it.
    pub origin: DVec2,
    pub dir: DVec2,
    pub length: f64,
    pub members: Vec<Member>,
    /// Its greatest height, bottom chord's underside to top chord's top.
    pub height: f64,
    pub warnings: Vec<String>,
}

impl Geometry {
    /// A point of its plane (m along, height) in the model.
    pub fn at(&self, p: DVec2) -> DVec3 {
        (self.origin + self.dir * p.x).extend(p.y)
    }

    /// Timber volume of all its members, m³.
    pub fn volume(&self) -> f64 {
        self.members
            .iter()
            .map(|m| m.length() * m.width * m.height)
            .sum()
    }
}

fn wh(section: &str) -> Option<(f64, f64)> {
    crate::framing::section(section).map(|s| (s.b, s.h))
}

/// The top of the top chords along the truss: (m along, height), where
/// the roof's underside is over it, its bends included.
fn top_line(model: &Model, roof: ElementId, a: DVec2, z: DVec2) -> Vec<DVec2> {
    let prof = crate::walls::TopProfile {
        faces: crate::walls::undersides(model, &[roof]),
        ..Default::default()
    };
    let len = a.distance(z);
    let mut ts = vec![0.0];
    ts.extend(prof.breaks(a, z));
    ts.push(1.0);
    // samples between the bends too, so an edge of the roof is found
    let n = (len / 0.25).ceil() as usize;
    ts.extend((1..n).map(|i| i as f64 / n as f64));
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    let mut pts: Vec<DVec2> = ts
        .iter()
        .filter_map(|t| {
            let p = a + (z - a) * *t;
            // a point right on the roof's edge may count as outside: look
            // half a millimetre in
            let toward = if *t > 0.5 { a - z } else { z - a } / len;
            prof.z_at(p)
                .or_else(|| prof.z_at(p + toward * 0.0005))
                .map(|h| DVec2::new(t * len, h))
        })
        .collect();
    // drop points on a straight run
    let mut out: Vec<DVec2> = vec![];
    for p in pts.drain(..) {
        if out.len() >= 2 {
            let (u, v) = (out[out.len() - 2], out[out.len() - 1]);
            // straight to about a hundredth of a degree
            if (v - u).perp_dot(p - u).abs() < 2e-4 * (v - u).length() * (p - u).length() {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}

/// Height of polyline `line` at `x` (linear between its points).
fn y_at(line: &[DVec2], x: f64) -> Option<f64> {
    if line.is_empty() || x < line[0].x - 1e-9 || x > line[line.len() - 1].x + 1e-9 {
        return None;
    }
    for w in line.windows(2) {
        if x <= w[1].x + 1e-9 {
            let dx = w[1].x - w[0].x;
            if dx.abs() < 1e-12 {
                return Some(w[0].y.max(w[1].y));
            }
            return Some(w[0].y + (w[1].y - w[0].y) * (x - w[0].x) / dx);
        }
    }
    line.last().map(|p| p.y)
}

/// Truss `e` laid out: the bottom chord straight from end to end, the top
/// chords under the roof, posts over its supports, and diagonals
/// (W) between at about [`Truss::panel`]. None for no truss or no roof.
pub fn geometry(model: &Model, e: &Element) -> Option<Geometry> {
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    let tr = of(e)?;
    let f = b.framing.as_ref()?;
    let plies = tr.plies.max(1) as f64;
    let (bw, bh) = wh(&f.section).unwrap_or((b.width, b.depth));
    let (tw, th) = wh(&tr.top).unwrap_or((bw, bh));
    let (ww, whh) = wh(&tr.web).unwrap_or((bw, 0.1));
    let (a, z) = (b.start, b.end);
    let len = a.distance(z);
    if len < 0.1 {
        return None;
    }
    let under = bearing(model, b);
    let mut g = Geometry {
        origin: a,
        dir: (z - a) / len,
        length: len,
        ..Default::default()
    };
    if let Some(own) = &tr.own {
        g.members = own
            .iter()
            .map(|m| Member {
                a: m.a + DVec2::Y * under,
                b: m.b + DVec2::Y * under,
                width: m.width * plies,
                height: m.height,
                chord: m.chord,
            })
            .collect();
        // each chord to its faces, measured plumb
        let chords = own
            .iter()
            .filter(|m| m.chord && (m.b.x - m.a.x).abs() > 0.01);
        let (lo, hi) = chords.fold((0.0_f64, bh), |(lo, hi), m| {
            let half = m.height / 2.0 * m.length() / (m.b.x - m.a.x).abs();
            (
                lo.min(m.a.y.min(m.b.y) - half),
                hi.max(m.a.y.max(m.b.y) + half),
            )
        });
        g.height = hi - lo;
        return Some(g);
    }
    let bottom = under + bh / 2.0;
    let chord_top = under + bh;
    g.members.push(Member {
        a: DVec2::new(0.0, bottom),
        b: DVec2::new(len, bottom),
        width: bw * plies,
        height: bh,
        chord: true,
    });
    let Some(roof) = roof_of(model, e) else {
        g.warnings
            .push("nad väzníkom nie je strecha: horné pásnice sa nedajú určiť".into());
        g.height = bh;
        return Some(g);
    };
    let top = top_line(model, roof, a, z);
    if top.len() < 2 {
        g.warnings
            .push("väzník leží mimo strechy: horné pásnice sa nedajú určiť".into());
        g.height = bh;
        return Some(g);
    }
    // the top chord's axis: under the roof by half its height square to
    // the slope, so its top face meets the roof's underside and never
    // stands through it (George 2026-12-07): plumb that is th / 2 / cos α,
    // at a bend the larger of the two slopes' (the chord kept under both)
    let plumb = |i: usize| -> f64 {
        let slope = |j: usize| -> Option<f64> {
            let (p, q) = (top.get(j)?, top.get(j + 1)?);
            let dx = q.x - p.x;
            (dx.abs() > 1e-9).then(|| ((q.y - p.y) / dx).abs())
        };
        let k = [i.checked_sub(1).and_then(slope), slope(i)]
            .into_iter()
            .flatten()
            .fold(0.0, f64::max);
        th / 2.0 * (1.0 + k * k).sqrt()
    };
    let axis: Vec<DVec2> = top
        .iter()
        .enumerate()
        .map(|(i, p)| DVec2::new(p.x, p.y - plumb(i)))
        .collect();
    // where the top chord's underside clears the bottom chord's top
    let clear = |x: f64| y_at(&axis, x).map(|y| y - th / 2.0 - chord_top);
    let (x0, x1) = (top[0].x, top[top.len() - 1].x);
    // the heels: the first and last point the top chord clears
    let solve = |from: f64, to: f64| -> Option<f64> {
        let n = 400;
        let mut prev: Option<(f64, f64)> = None;
        for i in 0..=n {
            let x = from + (to - from) * i as f64 / n as f64;
            let c = clear(x)?;
            if c >= 0.0 {
                return Some(match prev {
                    Some((px, pc)) if pc < 0.0 => px + (x - px) * (-pc) / (c - pc),
                    _ => x,
                });
            }
            prev = Some((x, c));
        }
        None
    };
    let (Some(h0), Some(h1)) = (solve(x0, x1), solve(x1, x0)) else {
        g.warnings.push(
            "strecha nad väzníkom je nižšie ako jeho spodná pásnica: väzník sa nedá vložiť".into(),
        );
        g.height = bh;
        return Some(g);
    };
    if h0 >= h1 {
        g.height = bh;
        return Some(g);
    }
    // the bottom chord out to the roof's edge, the roof meeting it inside
    for (h, edge) in [(h0, 0.0), (h1, len)] {
        // the makers' heel: the roof at least HEEL_OVER_CHORD over the
        // bottom chord at its end (their top chord runs into it there)
        let short = y_at(&top, edge).map_or(0.0, |z| chord_top + HEEL_OVER_CHORD - z);
        if short > 0.005 && (h - edge).abs() > 0.01 {
            g.warnings.push(format!(
                "pri okraji strechy chýba nad spodnou pásnicou {:.0} mm (strecha nižšie): zvýš strechu alebo skráť pásnicu",
                short * 1000.0
            ));
        }
    }
    // the top chords between the heels; where the bottom chord runs on
    // under the roof past a heel, the top chord runs on with it, lying on
    // it, to its end (the makers' heel, George 2026-12-09: "plynulo
    // napojiť"): cut there plumb and along the bottom chord's top
    let run_on = |h: f64, edge: f64| {
        (h - edge).abs() > 0.01 && y_at(&top, edge).is_some_and(|z| z > chord_top + 0.005)
    };
    let t0 = if run_on(h0, 0.0) { 0.0 } else { h0 };
    let t1 = if run_on(h1, len) { len } else { h1 };
    let mut pts: Vec<DVec2> = vec![DVec2::new(t0, y_at(&axis, t0).unwrap_or(bottom))];
    pts.extend(
        axis.iter()
            .copied()
            .filter(|p| p.x > t0 + 1e-6 && p.x < t1 - 1e-6),
    );
    pts.push(DVec2::new(t1, y_at(&axis, t1).unwrap_or(bottom)));
    for w in pts.windows(2) {
        g.members.push(Member {
            a: w[0],
            b: w[1],
            width: tw * plies,
            height: th,
            chord: true,
        });
    }
    // posts at the heels a roof edge leaves high
    let web_top = |x: f64| y_at(&axis, x).map(|y| y - th / 2.0).unwrap_or(chord_top);
    for (x, at_edge) in [(0.0, h0 <= 0.01), (len, h1 >= len - 0.01)] {
        if at_edge && web_top(x) - chord_top > 0.05 {
            g.members.push(Member {
                a: DVec2::new(x.clamp(ww / 2.0, len - ww / 2.0), chord_top),
                b: DVec2::new(x.clamp(ww / 2.0, len - ww / 2.0), web_top(x)),
                width: ww * plies,
                height: whh,
                chord: false,
            });
        }
    }
    // the webs between the outermost supports (or the heels)
    let sup = supports(model, e);
    let inside = |x: f64| x > h0 + 0.05 && x < h1 - 0.05;
    let posts: Vec<f64> = sup.iter().map(|s| s.t).filter(|x| inside(*x)).collect();
    let (sa, sb) = match (posts.first(), posts.last()) {
        (Some(p), Some(q)) if q - p > 0.3 => (*p, *q),
        _ => (h0, h1),
    };
    let panel = tr.panel.clamp(0.6, 4.0);
    // top nodes from heel to heel (as the makers do), at the chord's bends
    // and over inner supports, each run between split evenly
    let mut stops = vec![h0];
    stops.extend(
        axis.iter()
            .map(|p| p.x)
            .filter(|x| *x > h0 + 0.3 && *x < h1 - 0.3),
    );
    // (a bend near a support stays the node, the support's bottom node
    // moves under it below)
    let bends: Vec<f64> = stops.clone();
    stops.extend(
        posts.iter().copied().filter(|x| {
            *x > sa + 0.3 && *x < sb - 0.3 && bends.iter().all(|b| (b - x).abs() >= 0.3)
        }),
    );
    stops.push(h1);
    stops.sort_by(f64::total_cmp);
    stops.dedup_by(|x, y| (*x - *y).abs() < 0.3);
    let mut tops: Vec<f64> = vec![];
    for w in stops.windows(2) {
        let n = ((w[1] - w[0]) / panel).round().max(1.0) as usize;
        for i in 0..=n {
            tops.push(w[0] + (w[1] - w[0]) * i as f64 / n as f64);
        }
    }
    tops.sort_by(f64::total_cmp);
    tops.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    // the webs span the outermost supports: the top nodes over them
    tops.retain(|x| *x > sa + 0.3 && *x < sb - 0.3);
    let up = |x: f64| web_top(x) - chord_top > 0.08;
    let outer = |x: f64| (x - sa).abs() < 1e-6 || (x - sb).abs() < 1e-6;
    // W: from the support up to a top node, down halfway to the next…
    let mut zig: Vec<DVec2> = vec![DVec2::new(sa, chord_top)];
    for (i, x) in tops.iter().enumerate() {
        zig.push(DVec2::new(*x, web_top(*x)));
        let bottom_x = match tops.get(i + 1) {
            Some(next) => (x + next) / 2.0,
            None => sb,
        };
        zig.push(DVec2::new(bottom_x, chord_top));
    }
    if tops.is_empty() {
        // one panel: a post in the middle
        let m = (sa + sb) / 2.0;
        zig = vec![DVec2::new(m, chord_top), DVec2::new(m, web_top(m))];
    }
    // the bottom nodes over inner supports sit on them
    for p in zig.iter_mut() {
        if (p.y - chord_top).abs() < 1e-9 {
            if let Some(s) = posts
                .iter()
                .find(|s| !outer(**s) && (**s - p.x).abs() < panel / 2.0)
            {
                p.x = *s;
            }
        }
    }
    // posts over the inner supports (the outer ones start a diagonal)
    for x in &posts {
        // a support that already has diagonals meeting over it needs none
        let has = zig
            .iter()
            .any(|p| (p.x - x).abs() < 1e-6 && (p.y - chord_top).abs() < 1e-9)
            && zig.len() > 2;
        if up(*x) && !has && (!outer(*x) || tops.is_empty()) {
            g.members.push(Member {
                a: DVec2::new(*x, chord_top),
                b: DVec2::new(*x, web_top(*x)),
                width: ww * plies,
                height: whh,
                chord: false,
            });
        }
    }
    for w in zig.windows(2) {
        if w[0].distance(w[1]) > 0.08 && (up(w[0].x) || up(w[1].x)) {
            g.members.push(Member {
                a: w[0],
                b: w[1],
                width: ww * plies,
                height: whh,
                chord: false,
            });
        }
    }
    g.height = top
        .iter()
        .filter(|p| p.x >= h0 && p.x <= h1)
        .map(|p| p.y)
        .fold(chord_top, f64::max)
        - under;
    Some(g)
}

/// Truss `e`'s weight, kN: the maker's, else its members' timber volume
/// times `unit_weight` (kN/m³); none without either.
pub fn weight(model: &Model, e: &Element, unit_weight: Option<f64>) -> Option<f64> {
    let tr = of(e)?;
    if let Some(kg) = tr.mass.filter(|m| *m > 0.0) {
        return Some(kg * 9.81 / 1000.0);
    }
    let g = geometry(model, e)?;
    unit_weight.map(|w| g.volume() * w)
}

/// A fingerprint of a truss's shape, so equal trusses share a mark: its
/// kind, plies, sections, length and height to the cm.
pub fn shape_key(model: &Model, e: &Element) -> String {
    let Some(tr) = of(e) else {
        return String::new();
    };
    let h = match (&e.kind, roof_of(model, e)) {
        _ if tr.own.is_some() => geometry(model, e).map_or(0.0, |g| g.height),
        (ElementKind::Beam(b), Some(r)) => {
            top_line(model, r, b.start, b.end)
                .iter()
                .map(|p| p.y)
                .fold(f64::MIN, f64::max)
                - bearing(model, b)
        }
        _ => 0.0,
    };
    // and where it bears: a maker designs each truss for its supports
    let at: Vec<String> = supports(model, e)
        .iter()
        .map(|s| ((s.t * 100.0).round() as i64).to_string())
        .collect();
    // members set by hand: to the mm, whichever way each was drawn; those
    // still as the program lays them out are no other truss
    let mm = |v: f64| (v * 1000.0).round() as i64;
    let laid = tr.own.as_ref().and_then(|_| {
        let mut e = e.clone();
        if let ElementKind::Beam(b) = &mut e.kind {
            b.framing.as_mut()?.truss.as_mut()?.own = None;
        }
        own_members(model, &e)
    });
    let near = |a: &OwnMember, b: &OwnMember| {
        a.a.distance(b.a) < 5e-4
            && a.b.distance(b.b) < 5e-4
            && a.section() == b.section()
            && a.chord == b.chord
    };
    let same = match (&tr.own, &laid) {
        (Some(o), Some(l)) => o.len() == l.len() && o.iter().zip(l).all(|(a, b)| near(a, b)),
        _ => false,
    };
    let mut own: Vec<String> = tr
        .own
        .iter()
        .flatten()
        .filter(|_| !same)
        .map(|m| {
            let mut ends = [(mm(m.a.x), mm(m.a.y)), (mm(m.b.x), mm(m.b.y))];
            ends.sort();
            format!("|{ends:?}{}{}", m.section(), m.chord)
        })
        .collect();
    own.sort();
    format!(
        "{:?}|{}|{}|{}|{}|{}{}",
        tr.kind,
        tr.plies,
        tr.top,
        tr.web,
        (h * 100.0).round() as i64,
        at.join(","),
        own.concat()
    )
}

// ---------------------------------------------------------------- layout

/// How far in from the outer face of an end wall the first truss is, m:
/// 133 mm in the maker's plan of George's trusses (L.A.D. plus, TRUSS4,
/// "Kladečský plán" 44/10/857/2023).
pub const END_INSET: f64 = 0.133;

/// How the trusses of a roof are laid out ([`layout`]). The defaults
/// follow the maker's documents of George's trusses (L.A.D. plus, TRUSS4,
/// "Výrobní dokumentace po vaznících" 44/2/164/2023): spacing 1000 mm,
/// C24 45 mm thick, bottom chords 45 × 120, webs 45 × 75, the bottom
/// chord straight out to the roof's edge past the walls (V05: 872 mm).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutSettings {
    /// Centre to centre, m.
    pub spacing: f64,
    /// Bottom chord section (b/h mm).
    pub chord: String,
    /// Top chord section; empty the bottom chord's.
    pub top: String,
    pub web: String,
    /// Run the trusses across the shorter side (true) or the longer.
    pub across_short: bool,
    /// Where a hip end has its girder: the trusses lower than this, m,
    /// give way to jack trusses from the hip's eaves to the girder.
    pub min_height: f64,
    /// Plies of a hip's girder truss.
    pub girder_plies: u8,
    /// The thickness of a girder's timber, m: 2 × 45 mm by default
    /// (George 2026-12-06: girders are mostly doubled; the maker's 2023
    /// girder V12 was one of 70 mm).
    pub girder_thickness: f64,
    pub panel: f64,
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self {
            spacing: 1.0,
            chord: "45/120".into(),
            top: String::new(),
            web: "45/75".into(),
            across_short: true,
            min_height: 1.0,
            girder_plies: 2,
            girder_thickness: 0.045,
            panel: 2.0,
        }
    }
}

/// One truss of a layout: its bottom chord in plan, what it is, and how
/// high its bottom chord's top is (absolute).
#[derive(Clone, Debug, PartialEq)]
pub struct Planned {
    pub start: DVec2,
    pub end: DVec2,
    pub kind: TrussKind,
    pub plies: u8,
}

/// The longest run of a line inside `poly`: where it enters and leaves.
fn chord_in(poly: &[DVec2], p: DVec2, d: DVec2) -> Option<(f64, f64)> {
    let n = poly.len();
    let mut ts: Vec<f64> = vec![];
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let e = b - a;
        let den = d.perp_dot(e);
        if den.abs() < 1e-12 {
            continue;
        }
        let t = (a - p).perp_dot(e) / den;
        let s = (a - p).perp_dot(d) / den;
        if (-1e-9..=1.0 + 1e-9).contains(&s) {
            ts.push(t);
        }
    }
    ts.sort_by(f64::total_cmp);
    ts.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
    let mut best: Option<(f64, f64)> = None;
    for w in ts.windows(2) {
        let m = p + d * ((w[0] + w[1]) / 2.0);
        if crate::polygon::contains(poly, m) && best.is_none_or(|(a, b)| w[1] - w[0] > b - a) {
            best = Some((w[0], w[1]));
        }
    }
    best
}

/// The hips of roof `r` in plan, each from its low end to its high end:
/// the sloping folds the roof falls away from on both sides (a valley's
/// sides rise from it).
fn hip_lines(r: &crate::Roof, prof: &crate::walls::TopProfile) -> Vec<(DVec2, DVec2)> {
    let mut out = vec![];
    for e in r.edges() {
        if e.faces != 2 || (e.za - e.zb).abs() < 1e-3 {
            continue;
        }
        let (low, high) = if e.za < e.zb { (e.a, e.b) } else { (e.b, e.a) };
        let mid = (low + high) / 2.0;
        let n = (high - low).normalize_or_zero().perp() * 0.1;
        let z_mid = prof.z_at(mid);
        let falls = |p: DVec2| match (prof.z_at(p), z_mid) {
            (Some(z), Some(m)) => z < m - 1e-4,
            _ => true,
        };
        if falls(mid + n) && falls(mid - n) {
            out.push((low, high));
        }
    }
    out
}

/// The trusses for roof `roof`: parallel across it at `s.spacing`, each
/// bottom chord from eaves to eaves; where a hip end leaves them lower
/// than `s.min_height` the last tall one is a girder and jack trusses run
/// from the hip's eaves onto it. `bearing` is the bottom chord's
/// underside, absolute.
pub fn layout(model: &Model, roof: ElementId, bearing: f64, s: &LayoutSettings) -> Vec<Planned> {
    let Some(ElementKind::Roof(r)) = model.get(roof).map(|e| &e.kind) else {
        return vec![];
    };
    let eaves = r.eave_outline();
    if eaves.len() < 3 {
        return vec![];
    }
    let prof = crate::walls::TopProfile {
        faces: crate::walls::undersides(model, &[roof]),
        ..Default::default()
    };
    // the main direction: the longest boundary edge
    let n = r.boundary.len();
    let (mut along, mut best) = (DVec2::X, 0.0);
    for i in 0..n {
        let d = r.boundary[(i + 1) % n] - r.boundary[i];
        if d.length() > best {
            best = d.length();
            along = d / d.length();
        }
    }
    // trusses run square to the longer side (across the short span)
    let run = if s.across_short { along.perp() } else { along };
    let step_dir = run.perp();
    let proj = |p: DVec2| p.dot(step_dir);
    let (lo, hi) = eaves.iter().fold((f64::MAX, f64::MIN), |(a, b), p| {
        (a.min(proj(*p)), b.max(proj(*p)))
    });
    let origin = eaves[0];
    let spacing = s.spacing.clamp(0.3, 3.0);
    let chord_h = wh(&s.chord).map_or(0.15, |x| x.1);
    let top_h = wh(&s.top).map_or(chord_h, |x| x.1);
    // how tall a truss along line (offset `o` across) can be
    let height = |a: DVec2, b: DVec2| -> f64 {
        let n = (a.distance(b) / 0.1).ceil().max(1.0) as usize;
        (0..=n)
            .filter_map(|i| prof.z_at(a + (b - a) * (i as f64 / n as f64)))
            .fold(f64::MIN, f64::max)
            - bearing
    };
    let line_at = |o: f64| -> Option<(DVec2, DVec2)> {
        let p = origin + step_dir * (o - proj(origin));
        let (t0, t1) = chord_in(&eaves, p, run)?;
        Some((p + run * t0, p + run * t1))
    };
    // from the outer wall at one end to the other's, evenly, the step no
    // more than the spacing (the maker's plan: the first truss on the
    // end wall, 133 mm from its face)
    let (blo, bhi) = r.boundary.iter().fold((f64::MAX, f64::MIN), |(a, b), p| {
        (a.min(proj(*p)), b.max(proj(*p)))
    });
    let _ = (lo, hi);
    let inset = END_INSET.min((bhi - blo) / 2.0);
    let run_len = (bhi - blo - 2.0 * inset).max(0.0);
    let gaps = (run_len / spacing).ceil().max(1.0) as usize;
    let offs: Vec<f64> = (0..=gaps)
        .map(|i| blo + inset + run_len * i as f64 / gaps as f64)
        .collect();
    let tall = s.min_height.max(top_h + chord_h + 0.05);
    let mut lines: Vec<(f64, DVec2, DVec2, bool)> = offs
        .iter()
        .filter_map(|o| line_at(*o).map(|(a, b)| (*o, a, b, height(a, b) >= tall)))
        .collect();
    let mut out: Vec<Planned> = vec![];
    let first_tall = lines.iter().position(|l| l.3);
    let last_tall = lines.iter().rposition(|l| l.3);
    let (Some(ft), Some(lt)) = (first_tall, last_tall) else {
        return vec![];
    };
    let hip_start = ft > 0;
    let hip_end = lt + 1 < lines.len();
    for (i, l) in lines.iter().enumerate() {
        if i < ft || i > lt {
            continue;
        }
        let girder = (i == ft && hip_start) || (i == lt && hip_end);
        out.push(Planned {
            start: l.1,
            end: l.2,
            kind: if girder {
                TrussKind::Girder
            } else {
                TrussKind::Common
            },
            plies: if girder { s.girder_plies.max(1) } else { 1 },
        });
    }
    // the hip ends as the makers lay them out (L.A.D. plus, TRUSS4,
    // Sobrino – Zeleneč 2021, George 2026-12-07): a hip truss along each
    // hip from its eaves corner onto the girder; jack trusses from the
    // end's eaves in rows at the spacing from the end's middle out; in the
    // corners jack trusses square to the side eaves at the spacing back
    // from the girder, from the eaves onto the hip truss; a row meeting a
    // hip truss stops on it, the others run onto the girder
    let hips = hip_lines(r, &prof);
    for (girder, end_side) in [(ft, -1.0), (lt, 1.0)] {
        if (end_side < 0.0 && !hip_start) || (end_side > 0.0 && !hip_end) {
            continue;
        }
        let (go, ga, gb, _) = lines[girder];
        let gd = (gb - ga).normalize_or_zero();
        let glen = ga.distance(gb);
        let out_dir = step_dir * end_side;
        // how far out from the girder towards this end
        let beyond = |p: DVec2| (proj(p) - go) * end_side;
        // this end's hips: low end out past the girder, crossing its line
        let mut hip_trusses: Vec<(DVec2, DVec2)> = vec![];
        for (low, high) in &hips {
            if beyond(*low) <= 0.05 {
                continue;
            }
            let d = *high - *low;
            let den = d.dot(out_dir);
            if den.abs() < 1e-9 {
                continue;
            }
            // where the hip meets the girder's line (or its top, short of it)
            let t = (beyond(*low) / -den).min(1.0);
            if t <= 0.0 {
                continue;
            }
            let end = *low + d * t;
            if low.distance(end) < 0.3 {
                continue;
            }
            hip_trusses.push((*low, end));
            out.push(Planned {
                start: *low,
                end,
                kind: TrussKind::Hip,
                plies: 1,
            });
        }
        // where along the girder (from ga) a hip truss reaches out to
        // offset `o` from it
        let hip_at = |h: &(DVec2, DVec2), o: f64| -> Option<DVec2> {
            let (lo_o, hi_o) = (beyond(h.0), beyond(h.1));
            if (lo_o - hi_o).abs() < 1e-9 || o > lo_o + 1e-9 || o < hi_o - 1e-9 {
                return None;
            }
            Some(h.0 + (h.1 - h.0) * ((lo_o - o) / (lo_o - hi_o)))
        };
        // the corner jacks: lines parallel to the girder, a spacing apart
        // back from it, each from its side eaves in to the hip truss
        let end_wall = r
            .boundary
            .iter()
            .map(|p| beyond(*p))
            .fold(f64::MIN, f64::max);
        for h in &hip_trusses {
            let mut k = 1;
            loop {
                let o = spacing * k as f64;
                k += 1;
                let Some(on) = hip_at(h, o) else { break };
                // in over the walls clear of the end wall, or it has
                // nothing to sit on (or lies along the wall)
                if o > beyond(h.0) - 0.3
                    || o > end_wall - 0.2
                    || !crate::polygon::contains(&r.boundary, on)
                {
                    break;
                }
                // out to the side eaves the hip's corner is on
                let side = if (h.0 - on).dot(gd) >= 0.0 { gd } else { -gd };
                let Some((_, t1)) = chord_in(&eaves, on + side * 0.01, side) else {
                    continue;
                };
                let edge = on + side * (0.01 + t1.max(0.0));
                if edge.distance(on) < 0.3 {
                    continue;
                }
                out.push(Planned {
                    start: edge,
                    end: on,
                    kind: TrussKind::Jack,
                    plies: 1,
                });
            }
        }
        // the end's rows: from its middle out at the spacing, over the
        // building (a jack past the walls would have nothing to sit on),
        // none nearer a wall than 300 mm
        let (u0, u1) = match chord_in(&r.boundary, ga, gd) {
            Some((t0, t1)) => (t0.max(0.0), t1.min(glen)),
            None => (0.0, glen),
        };
        if u1 - u0 < 0.6 {
            continue;
        }
        let mid = (u0 + u1) / 2.0;
        let mut us: Vec<f64> = vec![mid];
        let mut k = 1.0;
        while mid + k * spacing <= u1 - 0.3 {
            us.push(mid - k * spacing);
            us.push(mid + k * spacing);
            k += 1.0;
        }
        us.sort_by(f64::total_cmp);
        for u in us {
            let on = ga + gd * u;
            let Some((_, t1)) = chord_in(&eaves, on + out_dir * 0.01, out_dir) else {
                continue;
            };
            let edge = on + out_dir * (0.01 + t1.max(0.0));
            // onto a hip truss it meets before the girder (never across it)
            let mut end = on;
            for h in &hip_trusses {
                if let Some(t) = cross(edge, on, h.0, h.1) {
                    let at = edge + (on - edge) * t;
                    if beyond(at) > 0.05 && edge.distance(at) < edge.distance(end) {
                        end = at;
                    }
                }
            }
            if edge.distance(end) < 0.3 {
                continue;
            }
            out.push(Planned {
                start: edge,
                end,
                kind: TrussKind::Jack,
                plies: 1,
            });
        }
    }
    lines.clear();
    out
}

/// Where the trusses of roof `roof` bear: the highest top of the bearing
/// walls, ring beams and wall plates under its eaves near its base (the
/// bottom chord's underside), absolute m.
pub fn bearing_for(model: &Model, roof: ElementId) -> Option<f64> {
    let Some(ElementKind::Roof(r)) = model.get(roof).map(|e| &e.kind) else {
        return None;
    };
    let base = r.base(model);
    let eaves = r.eave_outline();
    let rules = model
        .project_info()
        .map(|(_, p)| (*p.masonry).clone())
        .unwrap_or_default();
    let near = |top: f64| top <= base + 0.3 && top >= base - 1.5;
    let inside = |a: DVec2, b: DVec2| crate::polygon::contains(&eaves, (a + b) / 2.0);
    let mut best: Option<f64> = None;
    let mut put = |z: f64| best = Some(best.map_or(z, |b: f64| b.max(z)));
    for e in model.iter() {
        match &e.kind {
            ElementKind::Wall(w) if w.curtain.is_none() => {
                if !crate::masonry::is_bearing(model, w, &rules) || !inside(w.start, w.end) {
                    continue;
                }
                let top = crate::walls::base_z(model, w) + w.height;
                if near(top) {
                    put(top);
                }
            }
            ElementKind::Beam(b) => {
                let plate = b
                    .framing
                    .as_ref()
                    .is_some_and(|f| f.role == crate::framing::Role::WallPlate);
                if !(plate || crate::structural::is_ring_beam(e)) || !inside(b.start, b.end) {
                    continue;
                }
                let top = b.top(model);
                if near(top) {
                    put(top);
                }
            }
            _ => {}
        }
    }
    best
}

/// Seat beam `b`, a truss drawn by hand, on the walls under the roof
/// over its middle: its bottom chord's underside at their tops.
pub fn seat(model: &Model, b: &mut crate::Beam) {
    let mid = (b.start + b.end) / 2.0;
    let roof = model.iter().find_map(|o| match &o.kind {
        ElementKind::Roof(r) if crate::polygon::contains(&r.eave_outline(), mid) => Some(o.id),
        _ => None,
    });
    if let Some(z) = roof.and_then(|r| bearing_for(model, r)) {
        let top = model.level(b.level).map_or(0.0, |l| l.elevation)
            + crate::members::storey_height(model, b.level);
        b.top_offset = top - (z + b.depth);
    }
}

/// The height a truss stands at its end, from its bottom chord's
/// underside to the top of its top chord, over the bottom chord's depth:
/// the makers' trusses with the bottom chord out to the roof's edge stand
/// 160 mm there on a 120 mm chord (L.A.D. plus, TRUSS4: Duban – Dlhá
/// 2019 V01, Sobrino – Zeleneč 2021 V01, Kuchta – Dolné Dubové 2021 V01).
pub const HEEL_OVER_CHORD: f64 = 0.040;

/// How much roof `roof` has to go up for the trusses `plan` (bottom
/// chords' underside at `bearing`) to fit under it: at each truss's ends
/// its underside at least [`HEEL_OVER_CHORD`] over the bottom chord. Not
/// less than 0.
pub fn raise_for(
    model: &Model,
    roof: ElementId,
    bearing: f64,
    s: &LayoutSettings,
    plan: &[Planned],
) -> f64 {
    let prof = crate::walls::TopProfile {
        faces: crate::walls::undersides(model, &[roof]),
        ..Default::default()
    };
    let ch = wh(&s.chord).map_or(0.15, |x| x.1);
    let need = bearing + ch + HEEL_OVER_CHORD;
    let mut raise: f64 = 0.0;
    for p in plan {
        let d = (p.end - p.start).normalize_or_zero();
        // a hair inside each end: the edge itself may be just off the roof
        for at in [p.start + d * 0.01, p.end - d * 0.01] {
            if let Some(z) = prof.z_at(at) {
                raise = raise.max(need - z);
            }
        }
    }
    raise.max(0.0)
}

/// What [`place`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    pub common: usize,
    pub girders: usize,
    pub jacks: usize,
    pub hips: usize,
    pub removed: usize,
    pub bearing: f64,
    /// How much the roof was raised for the trusses to fit under it, m.
    pub raised: f64,
}

/// The trusses of roof `roof` laid out by `s` (see [`layout`]) as new
/// elements on the roof's level, those it had before removed; one whose
/// members were set by hand stays, with none laid out in its place.
pub fn place(
    model: &Model,
    roof: ElementId,
    s: &LayoutSettings,
) -> Result<(crate::Transaction, Placed), String> {
    let Some(re) = model.get(roof) else {
        return Err("Strecha nie je v modeli.".into());
    };
    let ElementKind::Roof(r) = &re.kind else {
        return Err("Vybraný prvok nie je strecha.".into());
    };
    let bearing = bearing_for(model, roof).ok_or_else(|| {
        "Pod strechou nie je nosná stena, veniec ani pomúrnica, na ktorú by väzníky dosadli."
            .to_string()
    })?;
    let mut plan = layout(model, roof, bearing, s);
    let kept: Vec<(DVec2, DVec2)> = model
        .iter()
        .filter(|e| of(e).is_some_and(|t| t.own.is_some()) && roof_of(model, e) == Some(roof))
        .filter_map(|e| match &e.kind {
            ElementKind::Beam(b) => Some((b.start, b.end)),
            _ => None,
        })
        .collect();
    plan.retain(|p| {
        let near = s.spacing.clamp(0.3, 3.0) / 4.0;
        !kept
            .iter()
            .any(|(a, b)| seg_dist(p.start, *a, *b) < near && seg_dist(p.end, *a, *b) < near)
    });
    if plan.is_empty() {
        return Err("Strecha je na väzníky príliš nízka alebo malá.".into());
    }
    let mut tx = crate::Transaction::new("Roof trusses");
    // the roof raised as little as it takes for every truss to fit under
    // it out to its ends (George 2026-12-07: "keď treba, strechu o ten
    // kúsok pridvihni")
    let raise = (raise_for(model, roof, bearing, s, &plan) * 1000.0).ceil() / 1000.0;
    if raise > 0.0 {
        let mut after = re.clone();
        if let ElementKind::Roof(r) = &mut after.kind {
            r.base_offset += raise;
        }
        tx = tx.replace(re.clone(), after);
    }
    let old: Vec<ElementId> = model
        .iter()
        .filter(|e| of(e).is_some_and(|t| t.own.is_none()) && roof_of(model, e) == Some(roof))
        .map(|e| e.id)
        .collect();
    let mut done = Placed {
        removed: old.len(),
        bearing,
        raised: raise.max(0.0),
        ..Default::default()
    };
    tx = tx.remove_all_cascade(model, &old);
    let (cb, ch) = wh(&s.chord).unwrap_or((0.05, 0.15));
    let level = r.level;
    let level_top = model.level(level).map_or(0.0, |l| l.elevation)
        + crate::members::storey_height(model, level);
    for p in plan {
        let mut f = crate::framing::Framing::new(crate::framing::Role::Truss);
        let girder = p.kind == TrussKind::Girder;
        // a girder of thicker timber, each section as wide
        let thick = |sec: &str| -> String {
            match (girder, wh(sec)) {
                (true, Some((_, h))) => {
                    format!("{:.0}/{:.0}", s.girder_thickness * 1000.0, h * 1000.0)
                }
                _ => sec.to_string(),
            }
        };
        let cb = if girder { s.girder_thickness } else { cb };
        f.section = format!("{:.0}/{:.0}", cb * 1000.0, ch * 1000.0);
        f.grade = "C24".into();
        f.truss = Some(Truss {
            kind: p.kind,
            plies: p.plies,
            top: if s.top.is_empty() {
                String::new()
            } else {
                thick(&s.top)
            },
            web: thick(&s.web),
            panel: s.panel,
            roof: Some(roof),
            ..Default::default()
        });
        let mut b = crate::Beam::new(level, p.start, p.end);
        b.width = cb * p.plies.max(1) as f64;
        b.depth = ch;
        b.top_offset = level_top - (bearing + ch);
        b.framing = Some(f);
        match p.kind {
            TrussKind::Common => done.common += 1,
            TrussKind::Girder => done.girders += 1,
            TrussKind::Jack => done.jacks += 1,
            TrussKind::Hip => done.hips += 1,
        }
        tx = tx.insert(Element::new("Priehradový väzník", ElementKind::Beam(b)));
    }
    Ok((tx, done))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polyline_is_read_between_its_points() {
        let l = [
            DVec2::new(0.0, 1.0),
            DVec2::new(2.0, 3.0),
            DVec2::new(4.0, 1.0),
        ];
        assert_eq!(y_at(&l, 1.0), Some(2.0));
        assert_eq!(y_at(&l, 3.0), Some(2.0));
        assert_eq!(y_at(&l, 5.0), None);
    }

    #[test]
    fn a_line_through_a_rectangle_is_cut_at_its_sides() {
        let r = [
            DVec2::new(0.0, 0.0),
            DVec2::new(10.0, 0.0),
            DVec2::new(10.0, 6.0),
            DVec2::new(0.0, 6.0),
        ];
        let (t0, t1) = chord_in(&r, DVec2::new(3.0, -5.0), DVec2::Y).unwrap();
        assert!((t0 - 5.0).abs() < 1e-9 && (t1 - 11.0).abs() < 1e-9);
    }
}
