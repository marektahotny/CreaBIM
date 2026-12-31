//! Underfloor heating loops in a room, as PilonDesigner's
//! `floorheat.ts`: the pipe laid as a double spiral, the supply going
//! in along every other inset of the room's outline and the return
//! coming back along those between, so the two lie side by side at the
//! spacing; a room with more loops is cut into strips across its longer
//! side, each with its own spiral. A room can be laid as a meander or
//! a double meander instead, or not drawn; an edge zone (by a window or a
//! door) is laid denser, and a place of reduced output (under a bed with
//! no legs) gives less by its own share (George 2026-11-27).

use glam::DVec2;
use serde::{Deserialize, Serialize};

/// A room's underfloor heating, as designed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Underfloor {
    /// The pipes' spacing, m.
    pub spacing: f64,
    /// How many loops the room is laid in.
    pub loops: u32,
    /// The floor finish's thermal resistance RλB, m²K/W; none takes it
    /// from the room's floor finish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_r: Option<f64>,
    /// How the pipe is laid in the plan.
    #[serde(default, skip_serializing_if = "Layout::is_default")]
    pub layout: Layout,
    /// Its edge zones and places of reduced output.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub zones: Vec<Zone>,
    /// Where its loops are split: across which way, and at which lines
    /// (x for a vertical split, y for a horizontal one, in the plan); none
    /// splits evenly across the longer side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
    /// The doorway its loops come in by from the manifold; none takes
    /// the one on the shortest way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<crate::ElementId>,
    /// At least this many loops, set by hand (or from the design's hint
    /// when the smallest presetting throttles too little): shorter loops
    /// lose less, so the index circuit's loss comes down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_loops: Option<u32>,
    /// Each loop's own spacing, m, by its number from 0 (George
    /// 2026-11-29: every loop its own); 0 or none takes `spacing`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub loop_spacing: Vec<f64>,
    /// How far the coil keeps off the walls, m, as the system board's maker
    /// asks; none keeps [`EDGE`]. Set from the design, not stored.
    #[serde(skip)]
    pub wall: Option<f64>,
}

/// How a room's loops are split, set by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Split {
    /// Vertical lines (x), else horizontal ones (y).
    pub vertical: bool,
    /// The lines, as many as loops less one; fewer are spread evenly.
    #[serde(default)]
    pub at: Vec<f64>,
}

impl Default for Underfloor {
    fn default() -> Self {
        Self {
            spacing: 0.15,
            loops: 1,
            finish_r: None,
            layout: Layout::default(),
            zones: vec![],
            split: None,
            door: None,
            min_loops: None,
            loop_spacing: vec![],
            wall: None,
        }
    }
}

/// How a room's pipe is laid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Layout {
    /// A double (bifilar) spiral, an edge zone laid in it.
    #[default]
    Spiral,
    /// A double spiral, the edge zone laid first, before the room.
    SpiralLeading,
    /// One pipe there and back across the room, the return along its edge.
    Meander,
    /// The supply and the return side by side, there and back.
    DoubleMeander,
    /// Designed, but not drawn in plans.
    Hidden,
}

impl Layout {
    pub const ALL: [Layout; 5] = [
        Layout::Hidden,
        Layout::Spiral,
        Layout::SpiralLeading,
        Layout::Meander,
        Layout::DoubleMeander,
    ];

    pub fn is_default(&self) -> bool {
        *self == Layout::Spiral
    }

    pub fn label(self) -> &'static str {
        match self {
            Layout::Hidden => "Not drawn",
            Layout::Spiral => "Spiral with an integrated edge zone",
            Layout::SpiralLeading => "Spiral with a leading edge zone",
            Layout::Meander => "Meander",
            Layout::DoubleMeander => "Double meander",
        }
    }
}

/// What a zone of a room's floor is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ZoneKind {
    /// An edge zone laid at its own, closer spacing, m.
    Edge { spacing: f64 },
    /// A place of reduced output: what it gives less, %.
    Reduced { percent: f64 },
    /// A hole: the system board, but no pipe in it.
    Hole,
}

/// An edge zone or a place of reduced output, drawn in the plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub kind: ZoneKind,
    pub outline: Vec<DVec2>,
    /// Off, it is kept but neither drawn nor counted.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub on: bool,
    /// An edge zone set off from an edge drawn along the heated field
    /// (George 2026-11-28): the dashed line's ends at its width from the
    /// edge, and the point of the edge its arrow points at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<[DVec2; 3]>,
}

fn yes() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

impl Zone {
    pub fn area(&self) -> f64 {
        crate::polygon::signed_area2(&self.outline).abs() / 2.0
    }
}

impl Underfloor {
    /// The spacing loop `i` (from 0) is laid at, m.
    pub fn spacing_at(&self, i: usize) -> f64 {
        self.loop_spacing
            .get(i)
            .copied()
            .filter(|t| *t > 0.0)
            .unwrap_or(self.spacing)
    }

    /// Some loop has a spacing of its own, other than the room's.
    pub fn loops_differ(&self) -> bool {
        (0..self.loops.max(1) as usize).any(|i| (self.spacing_at(i) - self.spacing).abs() > 1e-9)
    }

    /// Its zones that are on, of either kind.
    pub fn edges(&self) -> impl Iterator<Item = (&Zone, f64)> {
        self.zones
            .iter()
            .filter(|z| z.on)
            .filter_map(|z| match z.kind {
                ZoneKind::Edge { spacing } => Some((z, spacing)),
                _ => None,
            })
    }

    pub fn holes(&self) -> impl Iterator<Item = &Zone> {
        self.zones
            .iter()
            .filter(|z| z.on && matches!(z.kind, ZoneKind::Hole))
    }

    pub fn reduced(&self) -> impl Iterator<Item = (&Zone, f64)> {
        self.zones
            .iter()
            .filter(|z| z.on)
            .filter_map(|z| match z.kind {
                ZoneKind::Reduced { percent } => Some((z, percent)),
                _ => None,
            })
    }

    pub fn validate(&self) -> Result<(), String> {
        for z in &self.zones {
            if z.outline.len() < 3 {
                return Err("an underfloor heating zone needs three corners".into());
            }
            match z.kind {
                ZoneKind::Edge { spacing } if !(0.03..=0.5).contains(&spacing) => {
                    return Err("an edge zone's pipes are spaced 30 to 500 mm apart".into())
                }
                ZoneKind::Reduced { percent } if !(0.0..=100.0).contains(&percent) => {
                    return Err("a place of reduced output gives 0 to 100 % less".into())
                }
                _ => {}
            }
        }
        if !(self.spacing.is_finite() && (0.05..=0.5).contains(&self.spacing)) {
            return Err("underfloor pipes are spaced 50 to 500 mm apart".into());
        }
        if self.loops == 0 || self.loops > 50 {
            return Err("a room is laid in 1 to 50 loops".into());
        }
        Ok(())
    }
}

/// The edge zones `width` wide along the edge `line` drawn in the room
/// `room` (its outline), on the side the room lies (George 2026-11-28):
/// a piece a leg of the line, the line's corners mitred, each cut to
/// the room, with its dashed line and arrow ([`Zone::mark`]). `closed`
/// runs it round from the last point to the first too.
pub fn edge_zones(
    room: &[DVec2],
    line: &[DVec2],
    closed: bool,
    width: f64,
    spacing: f64,
) -> Vec<Zone> {
    let mut pts: Vec<DVec2> = line.to_vec();
    pts.dedup_by(|a, b| a.distance(*b) < 1e-6);
    if closed && pts.len() > 2 {
        pts.push(pts[0]);
    }
    let n = pts.len();
    if n < 2 || width <= 0.0 {
        return vec![];
    }
    // the side the room lies on, from the first leg's middle
    let leg = |i: usize| (pts[i + 1] - pts[i]).normalize_or_zero();
    let mid = (pts[0] + pts[1]) / 2.0;
    let left = leg(0).perp();
    let probe = 0.05_f64.min(width / 2.0);
    let side = if crate::polygon::contains(room, mid + left * probe) {
        1.0
    } else {
        -1.0
    };
    let normal = |i: usize| leg(i).perp() * side;
    // each point set off, mitred at the corners
    let off: Vec<DVec2> = (0..n)
        .map(|i| {
            let (a, b) = match (i, closed) {
                (0, true) => (normal(n - 2), normal(0)),
                (0, false) => (normal(0), normal(0)),
                (i, true) if i == n - 1 => (normal(n - 2), normal(0)),
                (i, false) if i == n - 1 => (normal(n - 2), normal(n - 2)),
                (i, _) => (normal(i - 1), normal(i)),
            };
            let m = a + b;
            let k = 1.0 + a.dot(b);
            let m = if k > 1e-6 { m / k } else { a };
            pts[i] + m * width
        })
        .collect();
    let mut out = vec![];
    for i in 0..n - 1 {
        let mut quad = vec![pts[i], pts[i + 1], off[i + 1], off[i]];
        if crate::polygon::signed_area2(&quad) < 0.0 {
            quad.reverse();
        }
        let cut = clip_convex(room, &quad);
        if cut.len() < 3 || crate::polygon::signed_area2(&cut).abs() < 1e-6 {
            continue;
        }
        out.push(Zone {
            kind: ZoneKind::Edge { spacing },
            outline: cut,
            on: true,
            mark: Some([off[i], off[i + 1], (pts[i] + pts[i + 1]) / 2.0]),
        });
    }
    out
}

/// `subject` cut to the convex, counter-clockwise `clip`
/// (Sutherland–Hodgman).
fn clip_convex(subject: &[DVec2], clip: &[DVec2]) -> Vec<DVec2> {
    let mut out: Vec<DVec2> = subject.to_vec();
    if crate::polygon::signed_area2(&out) < 0.0 {
        out.reverse();
    }
    for i in 0..clip.len() {
        let (a, b) = (clip[i], clip[(i + 1) % clip.len()]);
        let inside = |p: DVec2| (b - a).perp_dot(p - a) >= -1e-12;
        let input = std::mem::take(&mut out);
        let Some(&last) = input.last() else {
            return vec![];
        };
        let mut s = last;
        for &e in &input {
            let cross = |p: DVec2, q: DVec2| {
                let d = q - p;
                let den = (b - a).perp_dot(d);
                if den.abs() < 1e-15 {
                    q
                } else {
                    p + d * ((b - a).perp_dot(a - p) / den).clamp(0.0, 1.0)
                }
            };
            match (inside(e), inside(s)) {
                (true, true) => out.push(e),
                (true, false) => {
                    out.push(cross(s, e));
                    out.push(e);
                }
                (false, true) => out.push(cross(s, e)),
                _ => {}
            }
            s = e;
        }
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-9);
    out
}

/// The distance of `p` from the segment `a`–`b`.
fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let l = ab.length_squared();
    if l < 1e-18 {
        return p.distance(a);
    }
    p.distance(a + ab * ((p - a).dot(ab) / l).clamp(0.0, 1.0))
}

/// The field `outer` with the hole `hole` inside it, joined by a slit of
/// no width from the hole's nearest point to the nearest wall: one ring
/// the coil's rings can follow round the hole as well as the walls.
pub fn keyhole(outer: &[DVec2], hole: &[DVec2]) -> Vec<DVec2> {
    let (n, m) = (outer.len(), hole.len());
    // the hole the other way round from the field
    let mut h: Vec<DVec2> = hole.to_vec();
    if (crate::polygon::signed_area2(&h) > 0.0) == (crate::polygon::signed_area2(outer) > 0.0) {
        h.reverse();
    }
    // its corners and its sides' middles, each to its foot on each wall
    let mut best: Option<(f64, usize, Option<DVec2>, usize, DVec2)> = None;
    for j in 0..m {
        let mid = (h[j] + h[(j + 1) % m]) / 2.0;
        for (q, at) in [(h[j], None), (mid, Some(mid))] {
            for i in 0..n {
                let (a, b) = (outer[i], outer[(i + 1) % n]);
                let ab = b - a;
                let l = ab.length_squared();
                if l < 1e-18 {
                    continue;
                }
                let foot = a + ab * ((q - a).dot(ab) / l).clamp(0.0, 1.0);
                let d = q.distance(foot);
                if best.is_none_or(|b| d < b.0 - 1e-9) {
                    best = Some((d, j, at, i, foot));
                }
            }
        }
    }
    let Some((_, j, at, i, foot)) = best else {
        return outer.to_vec();
    };
    // the hole's ring from where the slit meets it, round and back to it
    let ring: Vec<DVec2> = match at {
        Some(mid) => std::iter::once(mid)
            .chain((1..=m).map(|k| h[(j + k) % m]))
            .chain(std::iter::once(mid))
            .collect(),
        None => (0..=m).map(|k| h[(j + k) % m]).collect(),
    };
    let mut out: Vec<DVec2> = outer[..=i].to_vec();
    if foot.distance(outer[i]) > 1e-9 {
        out.push(foot);
    }
    out.extend(ring);
    out.push(foot);
    out.extend(outer[i + 1..].iter().copied());
    out.dedup_by(|a, b| a.distance(*b) < 1e-9);
    out
}

/// The edge strip left free along the walls, m.
pub const EDGE: f64 = 0.1;

/// The outline moved in by `d` (its edges' crossings); none once an
/// edge is lost on the way.
pub fn inset_ring(o: &[DVec2], d: f64) -> Option<Vec<DVec2>> {
    inset_ring_by(o, &|_, _| d)
}

/// As [`inset_ring`], each edge `a`–`b` moved in by its own `d(a, b)`.
pub fn inset_ring_by(o: &[DVec2], d: &dyn Fn(DVec2, DVec2) -> f64) -> Option<Vec<DVec2>> {
    let n = o.len();
    if n < 3 {
        return None;
    }
    let sg = if crate::polygon::signed_area2(o) >= 0.0 {
        1.0
    } else {
        -1.0
    };
    let es: Vec<(DVec2, DVec2)> = (0..n)
        .map(|i| {
            let (a, b) = (o[i], o[(i + 1) % n]);
            let u = (b - a).normalize_or(DVec2::X);
            (u, a + DVec2::new(-u.y, u.x) * sg * d(a, b))
        })
        .collect();
    let vs: Vec<DVec2> = (0..n)
        .map(|i| {
            let (pu, pq) = es[(i + n - 1) % n];
            let (u, q) = es[i];
            let den = pu.perp_dot(u);
            if den.abs() < 1e-9 {
                return q;
            }
            pq + pu * ((q - pq).perp_dot(u) / den)
        })
        .collect();
    for i in 0..n {
        if (vs[(i + 1) % n] - vs[i]).dot(es[i].0) < 0.02 {
            return None;
        }
    }
    Some(vs)
}

/// A loop laid: the supply and the return as polylines, and the pipe's
/// length, m.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spiral {
    pub supply: Vec<DVec2>,
    pub ret: Vec<DVec2>,
    pub length: f64,
    /// More pieces of it: where an edge zone cuts it, and the edge zone's
    /// own; `true` for the supply.
    pub more: Vec<(Vec<DVec2>, bool)>,
    /// Its supply's and return's way in the room from where the pipes come
    /// in to its ends, along the walls through the yellow transit strip
    /// (George 2026-11-28); none when it starts right there.
    pub feed: Option<[Vec<DVec2>; 2]>,
}

impl Spiral {
    /// Every piece of it, `true` for the supply.
    pub fn pieces(&self) -> impl Iterator<Item = (&[DVec2], bool)> {
        [(&self.supply[..], true), (&self.ret[..], false)]
            .into_iter()
            .chain(self.more.iter().map(|(p, s)| (&p[..], *s)))
            .filter(|(p, _)| p.len() > 1)
    }
}

/// The double spiral in `outline` at spacing `t`, `edge` off the walls,
/// setting out from corner `start`. In a room that is not convex (an L)
/// the rings follow its whole outline until its narrower part is filled,
/// then go on round its largest convex part: one coil (George
/// 2026-11-28: as many coils drawn as there are loops).
pub fn spiral(outline: &[DVec2], t: f64, edge: f64, start: usize) -> Spiral {
    spiral_by(outline, t, start, &|_, _, j| edge + j as f64 * t)
}

/// As [`spiral`], ring `j` kept `d(a, b, j)` off each edge `a`–`b`: an
/// edge zone's rings closer along its edge, the same coil going on into
/// the rest of the room (George 2026-11-28: the supply and the return
/// still in turn, only denser there).
pub fn spiral_by(
    outline: &[DVec2],
    t: f64,
    start: usize,
    dist: &dyn Fn(DVec2, DVec2, usize) -> f64,
) -> Spiral {
    let n = outline.len();
    if n < 3 || t <= 0.0 {
        return Spiral::default();
    }
    let o: Vec<DVec2> = (0..n).map(|i| outline[(i + start) % n]).collect();
    let mut rings: Vec<Vec<DVec2>> = vec![];
    let mut current = o.clone();
    let mut raster: Option<Raster> = None;
    for j in 0..400 {
        let d = |a: DVec2, b: DVec2| dist(a, b, j);
        let ring = match inset_ring_by(&current, &d) {
            Some(r) => Some(r),
            None if rectilinear(&o) => {
                // the narrower part filled (round a unit along a wall,
                // George 2026-11-28): the rings go on round what is left
                // of the whole field, its part the last ring ended in
                let d = {
                    let mut v: Vec<f64> = (0..n).map(|i| dist(o[i], o[(i + 1) % n], j)).collect();
                    v.sort_by(|a, b| a.total_cmp(b));
                    v[v.len() / 2]
                };
                let near = rings.last().map(|r| r[r.len() - 1]);
                raster.get_or_insert_with(|| Raster::of(&o)).ring(d, near)
            }
            None => {
                // the narrower part filled: on round the largest convex
                // part it still has room in
                largest_convex(&current, 0)
                    .filter(|p| p.len() != current.len() || p != &current)
                    .and_then(|p| inset_ring_by(&p, &d).map(|r| (p, r)))
                    .map(|(p, r)| {
                        current = p;
                        r
                    })
            }
        };
        let Some(mut r) = ring else { break };
        // each ring set out from the corner nearest the last one's
        // (the first from the corner it is to set out from)
        {
            let at = rings.last().map_or(o[0], |prev| prev[0]);
            let k = (0..r.len())
                .min_by(|a, b| r[*a].distance(at).total_cmp(&r[*b].distance(at)))
                .unwrap_or(0);
            r.rotate_left(k);
        }
        rings.push(r);
    }
    let path = |seq: Vec<&Vec<DVec2>>| -> Vec<DVec2> {
        let mut pts: Vec<DVec2> = vec![];
        for (k, r) in seq.iter().enumerate() {
            let m = r.len();
            let (last, v0) = (r[m - 1], r[0]);
            let l = last.distance(v0).max(1e-9);
            let u = (v0 - last) / l;
            if k == 0 {
                pts.push(v0);
            }
            pts.extend(r.iter().skip(1).copied());
            match seq.get(k + 1) {
                Some(nx) => {
                    // the last edge ends on the line of the next ring's first
                    let (a, b) = (nx[0], nx[1]);
                    let w = b - a;
                    let den = u.perp_dot(w);
                    let d = if den.abs() < 1e-9 {
                        l - 2.0 * t
                    } else {
                        (a - last).perp_dot(w) / den
                    };
                    let s = last + u * d;
                    pts.push(s);
                    // on to the next ring square, never slanting across
                    // the rings between (George 2026-11-29: no pipe may
                    // cross another): when the next ring sets out parallel
                    // to this edge, a step across to its line first
                    let v = a - s;
                    let n = u.perp();
                    if v.dot(n).abs() > 1e-6 && v.dot(u).abs() > 1e-6 {
                        pts.push(s + n * v.dot(n));
                    }
                    if (s - a).dot(w) / w.length_squared().max(1e-12) < -1e-6 {
                        pts.push(a);
                    }
                }
                None => pts.push(last + u * (l - 2.0 * t).max(l / 2.0)),
            }
        }
        pts
    };
    let mut supply = path(rings.iter().step_by(2).collect());
    let ret = path(rings.iter().skip(1).step_by(2).collect());
    if let (false, Some(&end)) = (supply.is_empty(), ret.last()) {
        // the turn in the middle square, not a slant across the last
        // rings (George 2026-11-29: no pipe may cross another): on along
        // the last run, then across onto the return's end
        let s = supply[supply.len() - 1];
        let v = end - s;
        if v.x.abs() > 1e-6 && v.y.abs() > 1e-6 {
            let u = match supply.len() {
                n if n >= 2 => (s - supply[n - 2]).normalize_or_zero(),
                _ => DVec2::ZERO,
            };
            // of the two square turns the one crossing no ring
            let n = u.perp();
            let (c1, c2) = (s + u * v.dot(u), s + n * v.dot(n));
            let crossings = |c: DVec2| {
                [(s, c), (c, end)]
                    .iter()
                    .map(|(p, q)| {
                        supply[..supply.len().saturating_sub(1)]
                            .windows(2)
                            .chain(ret[..ret.len().saturating_sub(1)].windows(2))
                            .filter(|w| seg_cross(*p, *q, w[0], w[1]))
                            .count()
                    })
                    .sum::<usize>()
            };
            let c = if crossings(c2) < crossings(c1) || (u == DVec2::ZERO) {
                c2
            } else {
                c1
            };
            // a corner back along its last run: the run ends there, no
            // dead end of pipe doubling back on itself (George
            // 2026-11-30: "takto sa had nedá v realite urobiť")
            if (c - s).dot(u) < -1e-6 && supply.len() >= 2 {
                supply.pop();
                supply.push(c);
            } else if c.distance(s) > 1e-6 && c.distance(end) > 1e-6 {
                supply.push(c);
            }
        }
        supply.push(end);
    }
    // the return laid from the middle out to where it leaves, as every
    // coil's: its last point beside the supply's first, where the leads
    // come in (George 2026-11-29: the return's lead went into the middle
    // across every ring)
    let mut ret = ret;
    ret.reverse();
    let len = |q: &[DVec2]| q.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
    Spiral {
        length: len(&supply) + len(&ret),
        supply,
        ret,
        more: vec![],
        feed: None,
    }
}

/// Whether segments `a`–`b` and `c`–`d` cross inside both.
fn seg_cross(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let (r, q) = (b - a, d - c);
    let den = r.perp_dot(q);
    if den.abs() < 1e-12 {
        return false;
    }
    let t = (c - a).perp_dot(q) / den;
    let u = (c - a).perp_dot(r) / den;
    t > 1e-6 && t < 1.0 - 1e-6 && u > 1e-6 && u < 1.0 - 1e-6
}

/// A room's outline drawn a centimetre off square (a plaster's step
/// taken out) made square, so its parts can be cut square: each edge
/// along the axis it nearly runs along.
fn squared(poly: Vec<DVec2>) -> Vec<DVec2> {
    let n = poly.len();
    if n < 4 || !rectilinear(&poly) {
        return poly;
    }
    let mut out = poly.clone();
    for i in 0..n {
        let (a, b) = (out[i], out[(i + 1) % n]);
        let d = b - a;
        if i + 1 == n {
            break;
        }
        if d.y.abs() <= d.x.abs() {
            out[i + 1].y = a.y;
        } else {
            out[i + 1].x = a.x;
        }
    }
    // the last edge back to the first point along its axis too
    let (a, b) = (out[n - 1], out[0]);
    let d = b - a;
    if d.y.abs() <= d.x.abs() {
        out[n - 1].y = b.y;
    } else {
        out[n - 1].x = b.x;
    }
    if rectilinear(&out) {
        clean(out)
    } else {
        poly
    }
}

/// Its edges all along the axes (a few millimetres off still are).
fn rectilinear(poly: &[DVec2]) -> bool {
    (0..poly.len()).all(|i| {
        let d = poly[(i + 1) % poly.len()] - poly[i];
        d.x.abs() < 0.011 || d.y.abs() < 0.011
    })
}

/// A square field on a centimetre grid with each cell's distance to its
/// edge (the farther of the two axes', as a mitred inset takes it): the
/// rings inside it at any distance, whatever its shape (an arm of it
/// closing leaves the rest to go on round).
struct Raster {
    lo: DVec2,
    w: usize,
    h: usize,
    /// Each cell's distance in cells to the nearest cell outside.
    dist: Vec<u32>,
    /// The field's own coordinates, to snap a ring's onto.
    xs: Vec<f64>,
    ys: Vec<f64>,
}

const CELL: f64 = 0.01;

impl Raster {
    fn of(poly: &[DVec2]) -> Raster {
        let lo = poly.iter().fold(DVec2::splat(f64::MAX), |a, p| a.min(*p));
        let hi = poly.iter().fold(DVec2::splat(f64::MIN), |a, p| a.max(*p));
        let w = ((hi.x - lo.x) / CELL).round().max(1.0) as usize;
        let h = ((hi.y - lo.y) / CELL).round().max(1.0) as usize;
        let mut dist = vec![0u32; w * h];
        for y in 0..h {
            for x in 0..w {
                let c = lo + DVec2::new((x as f64 + 0.5) * CELL, (y as f64 + 0.5) * CELL);
                if crate::polygon::contains(poly, c) {
                    dist[y * w + x] = u32::MAX / 2;
                }
            }
        }
        // the chessboard distance, two passes
        let at = |d: &Vec<u32>, x: isize, y: isize| -> u32 {
            if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
                0
            } else {
                d[y as usize * w + x as usize]
            }
        };
        for y in 0..h as isize {
            for x in 0..w as isize {
                let i = y as usize * w + x as usize;
                if dist[i] == 0 {
                    continue;
                }
                let m = [(-1, -1), (0, -1), (1, -1), (-1, 0)]
                    .iter()
                    .map(|(dx, dy)| at(&dist, x + dx, y + dy))
                    .min()
                    .unwrap_or(0);
                dist[i] = dist[i].min(m + 1);
            }
        }
        for y in (0..h as isize).rev() {
            for x in (0..w as isize).rev() {
                let i = y as usize * w + x as usize;
                if dist[i] == 0 {
                    continue;
                }
                let m = [(1, 1), (0, 1), (-1, 1), (1, 0)]
                    .iter()
                    .map(|(dx, dy)| at(&dist, x + dx, y + dy))
                    .min()
                    .unwrap_or(0);
                dist[i] = dist[i].min(m + 1);
            }
        }
        Raster {
            lo,
            w,
            h,
            dist,
            xs: poly.iter().map(|p| p.x).collect(),
            ys: poly.iter().map(|p| p.y).collect(),
        }
    }

    /// The ring `d` in from the field's edge round its part nearest
    /// `near` (else its largest), none once nothing is left.
    fn ring(&self, d: f64, near: Option<DVec2>) -> Option<Vec<DVec2>> {
        let k = (d / CELL).round() as u32;
        let inside = |x: usize, y: usize| self.dist[y * self.w + x] > k;
        // its parts
        let mut part = vec![usize::MAX; self.w * self.h];
        let mut parts: Vec<Vec<usize>> = vec![];
        for start in 0..self.w * self.h {
            if part[start] != usize::MAX || !inside(start % self.w, start / self.w) {
                continue;
            }
            let id = parts.len();
            let mut cells = vec![];
            let mut stack = vec![start];
            part[start] = id;
            while let Some(i) = stack.pop() {
                cells.push(i);
                let (x, y) = (i % self.w, i / self.w);
                let mut push = |nx: usize, ny: usize| {
                    let j = ny * self.w + nx;
                    if part[j] == usize::MAX && inside(nx, ny) {
                        part[j] = id;
                        stack.push(j);
                    }
                };
                if x > 0 {
                    push(x - 1, y);
                }
                if x + 1 < self.w {
                    push(x + 1, y);
                }
                if y > 0 {
                    push(x, y - 1);
                }
                if y + 1 < self.h {
                    push(x, y + 1);
                }
            }
            parts.push(cells);
        }
        let centre = |i: usize| {
            self.lo
                + DVec2::new(
                    ((i % self.w) as f64 + 0.5) * CELL,
                    ((i / self.w) as f64 + 0.5) * CELL,
                )
        };
        let pick = match near {
            Some(p) => (0..parts.len()).min_by(|a, b| {
                let m = |k: usize| {
                    parts[k]
                        .iter()
                        .map(|i| centre(*i).distance_squared(p))
                        .fold(f64::MAX, f64::min)
                };
                m(*a).total_cmp(&m(*b))
            }),
            None => (0..parts.len()).max_by_key(|k| parts[*k].len()),
        }?;
        // a part too small for a ring of its own
        if parts[pick].len() < 9 {
            return None;
        }
        // its outline: the cells' edges with no cell of it beyond,
        // linked head to tail (counter-clockwise round it)
        let mine = |x: isize, y: isize| {
            x >= 0
                && y >= 0
                && (x as usize) < self.w
                && (y as usize) < self.h
                && part[y as usize * self.w + x as usize] == pick
        };
        let mut next: std::collections::BTreeMap<(isize, isize), (isize, isize)> =
            Default::default();
        for i in &parts[pick] {
            let (x, y) = ((i % self.w) as isize, (i / self.w) as isize);
            if !mine(x, y - 1) {
                next.insert((x, y), (x + 1, y));
            }
            if !mine(x + 1, y) {
                next.insert((x + 1, y), (x + 1, y + 1));
            }
            if !mine(x, y + 1) {
                next.insert((x + 1, y + 1), (x, y + 1));
            }
            if !mine(x - 1, y) {
                next.insert((x, y + 1), (x, y));
            }
        }
        // the outer loop: the one through its lowest corner
        let first = *next.keys().min_by_key(|(x, y)| (*y, *x))?;
        let mut pts = vec![first];
        let mut at = first;
        for _ in 0..next.len() + 1 {
            let n = *next.get(&at)?;
            if n == first {
                break;
            }
            pts.push(n);
            at = n;
        }
        // only its corners
        let m = pts.len();
        let corners: Vec<(isize, isize)> = (0..m)
            .filter(|&i| {
                let (p, c, q) = (pts[(i + m - 1) % m], pts[i], pts[(i + 1) % m]);
                (c.0 - p.0) * (q.1 - c.1) != (c.1 - p.1) * (q.0 - c.0)
            })
            .map(|i| pts[i])
            .collect();
        // on the grid's edge lines, the cells' borders the ring's own
        // line: snapped onto the field's line moved in by d
        let snap = |v: f64, own: &[f64]| {
            own.iter()
                .flat_map(|c| [c + d, c - d])
                .filter(|c| (c - v).abs() <= 1.5 * CELL)
                .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
                .unwrap_or(v)
        };
        let ring: Vec<DVec2> = corners
            .iter()
            .map(|(x, y)| {
                let p = self.lo + DVec2::new(*x as f64 * CELL, *y as f64 * CELL);
                DVec2::new(snap(p.x, &self.xs), snap(p.y, &self.ys))
            })
            .collect();
        let ring = clean(ring);
        (ring.len() >= 4).then_some(ring)
    }
}

/// `poly` with the small steps of its outline (a wall's plaster or a
/// centimetre's jog, shorter than `tol`) taken out, so they neither make
/// a convex part of their own nor stop a ring.
pub fn tidy(poly: &[DVec2], tol: f64) -> Vec<DVec2> {
    let mut out = clean(poly.to_vec());
    for _ in 0..64 {
        let m = out.len();
        if m <= 4 {
            break;
        }
        // a short edge: its ends become one point
        if let Some(k) = (0..m).find(|&k| out[k].distance(out[(k + 1) % m]) < tol) {
            let mid = (out[k] + out[(k + 1) % m]) / 2.0;
            out[k] = mid;
            out.remove((k + 1) % m);
            continue;
        }
        // a corner hardly off the line of its neighbours
        let off = (0..m).find(|&k| {
            let (p, c, q) = (out[(k + m - 1) % m], out[k], out[(k + 1) % m]);
            let w = q - p;
            w.length() > 1e-9 && (c - p).perp_dot(w).abs() / w.length() < tol / 4.0
        });
        match off {
            Some(k) => {
                out.remove(k);
            }
            None => break,
        }
    }
    out
}

fn plen(q: &[DVec2]) -> f64 {
    q.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Where line y = `y` (along axis `ax`'s other) crosses `poly`: the
/// first and the last crossing along `ax`.
fn span(poly: &[DVec2], ax: usize, y: f64) -> Option<(f64, f64)> {
    let o = 1 - ax;
    let mut xs: Vec<f64> = vec![];
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a[o] - y) * (b[o] - y) <= 0.0 && (a[o] - b[o]).abs() > 1e-12 {
            xs.push(a[ax] + (b[ax] - a[ax]) * (y - a[o]) / (b[o] - a[o]));
        }
    }
    let lo = xs.iter().copied().fold(f64::MAX, f64::min);
    let hi = xs.iter().copied().fold(f64::MIN, f64::max);
    (hi - lo > 1e-6).then_some((lo, hi))
}

fn pt(ax: usize, x: f64, y: f64) -> DVec2 {
    if ax == 0 {
        DVec2::new(x, y)
    } else {
        DVec2::new(y, x)
    }
}

/// The lines across the inset outline at `t` apart, along its longer
/// side: (y, x from, x to), and the axis they run along.
/// The rows' count and their (position, start, end).
type Rows = (usize, Vec<(f64, f64, f64)>);

fn rows(outline: &[DVec2], t: f64, edge: f64, first: f64) -> Option<Rows> {
    let o = inset_ring(outline, edge)?;
    let (lo, hi) = o.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let ax = usize::from(hi.x - lo.x < hi.y - lo.y);
    let oy = 1 - ax;
    let mut out = vec![];
    let mut y = lo[oy] + first;
    while y <= hi[oy] - 1e-6 && out.len() < 2000 {
        if let Some((a, b)) = span(&o, ax, y) {
            out.push((y, a, b));
        }
        y += t;
    }
    Some((ax, out))
}

/// One pipe there and back across `outline` at spacing `t`, `edge` off
/// the walls; the return runs back along the edge.
pub fn meander(outline: &[DVec2], t: f64, edge: f64) -> Spiral {
    meander_at(outline, t, edge, 0.0)
}

/// [`meander`] with its first row `first` in from the edge.
fn meander_at(outline: &[DVec2], t: f64, edge: f64, first: f64) -> Spiral {
    if outline.len() < 3 || t <= 0.0 {
        return Spiral::default();
    }
    let Some((ax, mut rs)) = rows(outline, t, edge, first) else {
        return Spiral::default();
    };
    // an even number of rows: it ends on the side it set out from
    if rs.len() % 2 == 1 && rs.len() > 1 {
        rs.pop();
    }
    if rs.is_empty() {
        return Spiral::default();
    }
    // the serpentine keeps a spacing clear of the return along the side
    let mut supply = vec![];
    for (k, (y, a, b)) in rs.iter().enumerate() {
        let (a, b) = (a + t, *b);
        if k % 2 == 0 {
            supply.extend([pt(ax, a, *y), pt(ax, b, *y)]);
        } else {
            supply.extend([pt(ax, b, *y), pt(ax, a, *y)]);
        }
    }
    let (y0, a0, _) = rs[0];
    let (y1, a1, _) = rs[rs.len() - 1];
    let last = *supply.last().unwrap();
    let ret = vec![last, pt(ax, a1.min(a0), y1), pt(ax, a1.min(a0), y0)];
    let ret = if (last - ret[1]).length() < 1e-9 {
        ret[1..].to_vec()
    } else {
        ret
    };
    Spiral {
        length: plen(&supply) + plen(&ret),
        supply,
        ret,
        more: vec![],
        feed: None,
    }
}

/// `lay` over `part` mirrored whichever way brings its ends nearest
/// `from` (where the pipes come in), and mirrored back.
fn oriented(part: &[DVec2], from: Option<DVec2>, lay: &dyn Fn(&[DVec2]) -> Spiral) -> Spiral {
    let Some(f) = from else {
        return lay(part);
    };
    let (lo, hi) = part.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let c = (lo + hi) / 2.0;
    let mut best: Option<(f64, Spiral)> = None;
    for (fx, fy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let m = |p: DVec2| DVec2::new(c.x + (p.x - c.x) * fx, c.y + (p.y - c.y) * fy);
        let mut o: Vec<DVec2> = part.iter().map(|p| m(*p)).collect();
        // mirrored once it turns the other way round
        if fx * fy < 0.0 {
            o.reverse();
        }
        let mut sp = lay(&o);
        for q in sp.supply.iter_mut().chain(sp.ret.iter_mut()) {
            *q = m(*q);
        }
        let (Some(a), Some(b)) = (sp.supply.first(), sp.ret.last()) else {
            continue;
        };
        let d = a.distance(f) + b.distance(f);
        if best.as_ref().is_none_or(|(bd, _)| d < *bd - 1e-9) {
            best = Some((d, sp));
        }
    }
    best.map_or_else(|| lay(part), |b| b.1)
}

/// A meander's ends brought to the door when it opens on its first row
/// (George 2026-11-30, 1.08: the return's lead ran along the supply's
/// first row to the door): the first row starts half a spacing past the
/// door, the return comes on along the row's freed part and ends half a
/// spacing short of it, so both leads go straight out through the door.
fn at_door(mut sp: Spiral, from: Option<DVec2>, t: f64) -> Spiral {
    let (Some(f), true) = (from, sp.supply.len() >= 2) else {
        return sp;
    };
    let (s0, s1) = (sp.supply[0], sp.supply[1]);
    let row = s1 - s0;
    let len = row.length();
    if len < 1e-9 {
        return sp;
    }
    let u = row / len;
    let Some(&r) = sp.ret.last() else {
        return sp;
    };
    // the return ends beside the supply's start, behind it along the row
    if (r - s0).dot(u) > -1e-9 || (r - s0).perp_dot(u).abs() > 1e-6 {
        return sp;
    }
    let d = (f - s0).dot(u);
    if d <= 0.0 || d + t / 2.0 >= len - t {
        return sp;
    }
    sp.supply[0] = s0 + u * (d + t / 2.0);
    let end = s0 + u * (d - t / 2.0);
    sp.length += r.distance(end) - (d + t / 2.0);
    sp.ret.push(end);
    sp
}

/// A meander laid each way its ends come nearest `from`, brought to the
/// door ([`at_door`]): the nearest, or with `flip` the nearest of those
/// running the other way along its first row.
fn meander_door(
    part: &[DVec2],
    from: Option<DVec2>,
    t: f64,
    flip: bool,
    lay: &dyn Fn(&[DVec2]) -> Spiral,
) -> Spiral {
    let Some(f) = from else {
        return lay(part);
    };
    let (lo, hi) = part.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let c = (lo + hi) / 2.0;
    let mut all: Vec<(f64, Spiral)> = vec![];
    for (fx, fy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let m = |p: DVec2| DVec2::new(c.x + (p.x - c.x) * fx, c.y + (p.y - c.y) * fy);
        let mut o: Vec<DVec2> = part.iter().map(|p| m(*p)).collect();
        if fx * fy < 0.0 {
            o.reverse();
        }
        let mut sp = lay(&o);
        for q in sp.supply.iter_mut().chain(sp.ret.iter_mut()) {
            *q = m(*q);
        }
        let sp = at_door(sp, from, t);
        let (Some(a), Some(b)) = (sp.supply.first(), sp.ret.last()) else {
            continue;
        };
        all.push((a.distance(f) + b.distance(f), sp));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, best)) = all.first() else {
        return lay(part);
    };
    if !flip {
        return best.clone();
    }
    // the other way along the first row: its supply runs the other way
    let dir = |sp: &Spiral| match (sp.supply.first(), sp.supply.get(1)) {
        (Some(a), Some(b)) => (*b - *a).normalize_or_zero(),
        _ => DVec2::ZERO,
    };
    let d0 = dir(best);
    all.iter()
        .find(|(_, sp)| dir(sp).dot(d0) < -0.5)
        .map_or_else(|| best.clone(), |x| x.1.clone())
}

/// One pipe's supply and return run on into each other, split again at
/// half its length: the water is the supply's till there.
fn split_half(sp: Spiral) -> Spiral {
    let mut all = sp.supply.clone();
    match (all.last(), sp.ret.first()) {
        (Some(a), Some(b)) if a.distance(*b) < 1e-9 => all.extend(sp.ret.iter().skip(1)),
        _ => all.extend(sp.ret.iter()),
    }
    let total = plen(&all);
    if all.len() < 2 || total <= 0.0 {
        return sp;
    }
    let half = total / 2.0;
    let mut run = 0.0;
    let mut supply = vec![all[0]];
    let mut ret = vec![];
    for w in all.windows(2) {
        let l = w[0].distance(w[1]);
        if ret.is_empty() && run + l >= half {
            let m = w[0].lerp(w[1], ((half - run) / l.max(1e-12)).clamp(0.0, 1.0));
            supply.push(m);
            ret.push(m);
            ret.push(w[1]);
        } else if ret.is_empty() {
            supply.push(w[1]);
        } else {
            ret.push(w[1]);
        }
        run += l;
    }
    Spiral {
        length: sp.length,
        supply,
        ret,
        more: sp.more,
        feed: sp.feed,
    }
}

/// The open polyline `p` moved sideways by `d` (left of its way), its
/// corners mitred.
fn offset(p: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = p.len();
    if n < 2 {
        return p.to_vec();
    }
    let nrm = |a: DVec2, b: DVec2| {
        let u = (b - a).normalize_or(DVec2::X);
        DVec2::new(-u.y, u.x)
    };
    (0..n)
        .map(|i| {
            if i == 0 {
                p[0] + nrm(p[0], p[1]) * d
            } else if i == n - 1 {
                p[n - 1] + nrm(p[n - 2], p[n - 1]) * d
            } else {
                let (n0, n1) = (nrm(p[i - 1], p[i]), nrm(p[i], p[i + 1]));
                let m = (n0 + n1).normalize_or(n0);
                p[i] + m * (d / m.dot(n0).max(0.2))
            }
        })
        .collect()
}

/// The supply and the return side by side at `t`, there and back across
/// `outline` as one meander of pairs, `edge` off the walls.
pub fn double_meander(outline: &[DVec2], t: f64, edge: f64) -> Spiral {
    if outline.len() < 3 || t <= 0.0 {
        return Spiral::default();
    }
    // the pairs' middle lines, 2t apart, half a spacing off the edge
    let Some((ax, rs)) = rows(outline, 2.0 * t, edge + t / 2.0, 0.0) else {
        return Spiral::default();
    };
    if rs.is_empty() {
        return Spiral::default();
    }
    let mut mid = vec![];
    for (k, (y, a, b)) in rs.iter().enumerate() {
        if k % 2 == 0 {
            mid.extend([pt(ax, *a, *y), pt(ax, *b, *y)]);
        } else {
            mid.extend([pt(ax, *b, *y), pt(ax, *a, *y)]);
        }
    }
    let mut supply = offset(&mid, t / 2.0);
    let mut ret = offset(&mid, -t / 2.0);
    // the far end: the supply turns into the return
    if let Some(&end) = ret.last() {
        supply.push(end);
    }
    ret.reverse();
    Spiral {
        length: plen(&supply) + plen(&ret),
        supply,
        ret,
        more: vec![],
        feed: None,
    }
}

/// `poly` with no repeated points, nor corners on a straight line (the
/// spikes a cut leaves along itself).
fn clean(mut out: Vec<DVec2>) -> Vec<DVec2> {
    loop {
        let m = out.len();
        if m < 3 {
            return out;
        }
        let k = (0..m).find(|&k| {
            let (p, c, q) = (out[(k + m - 1) % m], out[k], out[(k + 1) % m]);
            c.distance(q) < 1e-6 || (c - p).perp_dot(q - c).abs() < 1e-9
        });
        match k {
            Some(k) => {
                out.remove(k);
            }
            None => return out,
        }
    }
}

/// `poly` cut by the line through `a` along `d`: the parts left and
/// right of it.
fn halves(poly: &[DVec2], a: DVec2, d: DVec2) -> (Vec<DVec2>, Vec<DVec2>) {
    let side = |p: DVec2| d.perp_dot(p - a);
    let clip = |keep: f64| -> Vec<DVec2> {
        let mut out: Vec<DVec2> = vec![];
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let (sp, sq) = (side(p) * keep, side(q) * keep);
            if sp >= -1e-9 {
                out.push(p);
            }
            if (sp > 1e-9 && sq < -1e-9) || (sp < -1e-9 && sq > 1e-9) {
                out.push(p + (q - p) * (sp / (sp - sq)));
            }
        }
        clean(out)
    };
    (clip(1.0), clip(-1.0))
}

/// `poly` cut into convex parts at its inner corners (an L-shaped room
/// into two), so each can be laid by itself.
pub fn convex_parts(poly: &[DVec2]) -> Vec<Vec<DVec2>> {
    fn go(poly: Vec<DVec2>, depth: u32, out: &mut Vec<Vec<DVec2>>) {
        let n = poly.len();
        let area = crate::polygon::signed_area2(&poly);
        if n < 3 || area.abs() < 1e-6 {
            return;
        }
        let sg = area.signum();
        // an inner (reflex) corner
        let reflex = (0..n).find(|&i| {
            let (p, c, q) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
            (c - p).perp_dot(q - c) * sg < -1e-9
        });
        let Some(i) = reflex.filter(|_| depth < 12) else {
            out.push(poly);
            return;
        };
        let (p, c) = (poly[(i + n - 1) % n], poly[i]);
        let (l, r) = halves(&poly, c, c - p);
        let big = |q: &Vec<DVec2>| q.len() >= 3 && crate::polygon::signed_area2(q).abs() > 1e-4;
        if !big(&l) || !big(&r) {
            out.push(poly);
            return;
        }
        go(l, depth + 1, out);
        go(r, depth + 1, out);
    }
    let mut out = vec![];
    go(clean(poly.to_vec()), 0, &mut out);
    if out.is_empty() {
        out.push(poly.to_vec());
    }
    out
}

/// The largest convex piece of `poly` cut off at its inner corners,
/// along either of their sides (of an L, its larger arm whole).
fn largest_convex(poly: &[DVec2], depth: u32) -> Option<Vec<DVec2>> {
    let poly = clean(poly.to_vec());
    let n = poly.len();
    let area = crate::polygon::signed_area2(&poly);
    if n < 3 || area.abs() < 1e-4 {
        return None;
    }
    let sg = area.signum();
    let reflex: Vec<usize> = (0..n)
        .filter(|&i| {
            let (p, c, q) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
            (c - p).perp_dot(q - c) * sg < -1e-9
        })
        .collect();
    if reflex.is_empty() {
        return Some(poly);
    }
    if depth > 3 {
        return None;
    }
    let mut best: Option<Vec<DVec2>> = None;
    for &i in reflex.iter().take(4) {
        let (p, c, q) = (poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]);
        for dir in [c - p, q - c] {
            let (l, r) = halves(&poly, c, dir);
            for h in [l, r] {
                if h.len() < 3 || h.len() == n && h == poly {
                    continue;
                }
                if let Some(x) = largest_convex(&h, depth + 1) {
                    let a = crate::polygon::signed_area2(&x).abs();
                    if best
                        .as_ref()
                        .is_none_or(|b| a > crate::polygon::signed_area2(b).abs())
                    {
                        best = Some(x);
                    }
                }
            }
        }
    }
    best
}

/// The pieces of polyline `p` outside polygon `poly`.
pub fn outside(p: &[DVec2], poly: &[DVec2]) -> Vec<Vec<DVec2>> {
    let n = poly.len();
    let mut out: Vec<Vec<DVec2>> = vec![];
    let mut cur: Vec<DVec2> = vec![];
    for w in p.windows(2) {
        let (a, b) = (w[0], w[1]);
        let mut ts = vec![0.0, 1.0];
        for i in 0..n {
            let (c, d) = (poly[i], poly[(i + 1) % n]);
            let (r, s) = (b - a, d - c);
            let den = r.perp_dot(s);
            if den.abs() < 1e-12 {
                continue;
            }
            let u = (c - a).perp_dot(s) / den;
            let v = (c - a).perp_dot(r) / den;
            if (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) {
                ts.push(u);
            }
        }
        ts.sort_by(f64::total_cmp);
        for k in 0..ts.len() - 1 {
            let (t0, t1) = (ts[k], ts[k + 1]);
            if t1 - t0 < 1e-9 {
                continue;
            }
            let (x, y) = (a + (b - a) * t0, a + (b - a) * t1);
            if crate::polygon::contains(poly, (x + y) / 2.0) {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            } else {
                if cur.last().is_none_or(|l| l.distance(x) > 1e-9) {
                    if cur.len() > 1 {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur = vec![x];
                }
                cur.push(y);
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// The room cut into `n` strips across its longer side, a loop each.
pub fn zones(outline: &[DVec2], n: usize) -> Vec<Vec<DVec2>> {
    split_zones(outline, n, None)
}

/// The lines the room's `n` loops are split at, and which way they run
/// (`true`: vertical, x = c): those set by hand, the rest spread evenly.
pub fn split_lines(outline: &[DVec2], n: usize, split: Option<&Split>) -> (bool, Vec<f64>) {
    let (lo, hi) = outline.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let vertical = split.map_or(hi.x - lo.x >= hi.y - lo.y, |s| s.vertical);
    let ax = usize::from(!vertical);
    if n <= 1 {
        return (vertical, vec![]);
    }
    let mut at: Vec<f64> = split
        .map(|s| {
            s.at.iter()
                .copied()
                .filter(|c| *c > lo[ax] + 0.05 && *c < hi[ax] - 0.05)
                .collect()
        })
        .unwrap_or_default();
    at.truncate(n - 1);
    at.sort_by(f64::total_cmp);
    if at.len() < n - 1 {
        // spread the rest over what is left after the last set
        let from = at.last().copied().unwrap_or(lo[ax]);
        let left = n - 1 - at.len();
        let step = (hi[ax] - from) / (left + 1) as f64;
        for k in 1..=left {
            at.push(from + k as f64 * step);
        }
    }
    (vertical, at)
}

/// The room cut into `n` strips at the split's lines, a loop each.
pub fn split_zones(outline: &[DVec2], n: usize, split: Option<&Split>) -> Vec<Vec<DVec2>> {
    if n <= 1 || outline.len() < 3 {
        return vec![outline.to_vec()];
    }
    let (vertical, lines) = split_lines(outline, n, split);
    let ax = usize::from(!vertical);
    // the half plane q[ax] ≥ c (keep 1) or ≤ c (keep −1)
    let clip = |poly: &[DVec2], c: f64, keep: f64| -> Vec<DVec2> {
        let mut out = vec![];
        for i in 0..poly.len() {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            let (ia, ib) = ((a[ax] - c) * keep >= -1e-9, (b[ax] - c) * keep >= -1e-9);
            if ia {
                out.push(a);
            }
            if ia != ib {
                out.push(a + (b - a) * ((c - a[ax]) / (b[ax] - a[ax])));
            }
        }
        out
    };
    let mut out: Vec<Vec<DVec2>> = vec![];
    for i in 0..n {
        let mut z = outline.to_vec();
        if i > 0 {
            z = clip(&z, lines[i - 1], 1.0);
        }
        if i < n - 1 {
            z = clip(&z, lines[i], -1.0);
        }
        let m = z.len();
        let z: Vec<DVec2> = (0..m)
            .filter(|&k| z[k].distance(z[(k + 1) % m]) > 1e-6)
            .map(|k| z[k])
            .collect();
        if z.len() >= 3 {
            out.push(z);
        }
    }
    if out.is_empty() {
        vec![outline.to_vec()]
    } else {
        out
    }
}

/// The loops of a room with outline `outline`, laid as designed: none
/// when it is not drawn; an edge zone's pipe laid at its own spacing, the
/// room's kept out of it.
pub fn loops(outline: &[DVec2], u: &Underfloor) -> Vec<Spiral> {
    loops_from(outline, u, None)
}

/// The loops, each spiral setting out from its corner nearest `from`
/// (where the pipes come in from the manifold).
pub fn loops_from(outline: &[DVec2], u: &Underfloor, from: Option<DVec2>) -> Vec<Spiral> {
    loops_banded(outline, u, from, &[])
}

/// The loops, kept out of `bands` too: the yellow strips other rooms'
/// pipes pass through it in along its walls (George 2026-11-28).
pub fn loops_banded(
    outline: &[DVec2],
    u: &Underfloor,
    from: Option<DVec2>,
    bands: &[Vec<DVec2>],
) -> Vec<Spiral> {
    loops_banded_flip(outline, u, from, bands, false)
}

/// [`loops_banded`], a single meander laid the other way along its rows
/// with `flip` (its ends at the door still): where the pipes come
/// through the door the other way round, so their leads cross none.
///
/// Kept for the same room: every edit lays the pipes of the whole house
/// anew, and most of its rooms are as they were (2026-12-30).
pub fn loops_banded_flip(
    outline: &[DVec2],
    u: &Underfloor,
    from: Option<DVec2>,
    bands: &[Vec<DVec2>],
    flip: bool,
) -> Vec<Spiral> {
    type Kept = std::collections::HashMap<String, Vec<Spiral>>;
    static LAID: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
    // printed numbers tell one f64 from any other
    let key = format!("{outline:?}{u:?}{from:?}{bands:?}{flip}");
    let kept = |f: &mut dyn FnMut(&mut Kept)| {
        let mut m = LAID.lock().unwrap_or_else(|e| e.into_inner());
        f(m.get_or_insert_default());
    };
    let mut hit = None;
    kept(&mut |m| hit = m.get(&key).cloned());
    if let Some(laid) = hit {
        return laid;
    }
    let laid = loops_banded_now(outline, u, from, bands, flip);
    kept(&mut |m| {
        if m.len() >= 500 {
            m.clear();
        }
        m.insert(key.clone(), laid.clone());
    });
    laid
}

fn loops_banded_now(
    outline: &[DVec2],
    u: &Underfloor,
    from: Option<DVec2>,
    bands: &[Vec<DVec2>],
    flip: bool,
) -> Vec<Spiral> {
    let edge = u.wall.filter(|w| *w > 0.0).unwrap_or(EDGE);
    let tidied = squared(tidy(outline, 0.05));
    let strips = split_zones(&tidied, u.loops.max(1) as usize, u.split.as_ref());
    // the holes along the walls (under kitchen units) taken off the field
    // the coil is laid in, so it goes round them as one pipe
    let holes: Vec<&[DVec2]> = u.holes().map(|z| &z.outline[..]).collect();
    let strips: Vec<Vec<DVec2>> = strips
        .into_iter()
        .map(|z| {
            if holes.is_empty() {
                return z;
            }
            let mut f = square_less(&z, &holes)
                .filter(|r| r.len() >= 3)
                .unwrap_or(z);
            // a hole inside the field, off the walls: the field bridged
            // to it from the nearest wall, so the rings go round it too
            // (George 2026-11-28: not only cut)
            for h in &holes {
                if h.len() >= 3
                    && h.iter().all(|p| {
                        crate::polygon::contains(&f, *p)
                            && f.iter()
                                .enumerate()
                                .all(|(i, a)| seg_dist(*p, *a, f[(i + 1) % f.len()]) > edge)
                    })
                {
                    f = keyhole(&f, h);
                }
            }
            f
        })
        .collect();
    // the pipes to each loop along the walls, their strip carved off the
    // loops they pass (George 2026-11-28)
    let plan = from.and_then(|f| lanes(&tidied, &strips, f, edge, bands));
    let all_bands: Vec<Vec<DVec2>> = plan
        .iter()
        .flat_map(|p| p.bands.iter().cloned())
        .chain(bands.iter().cloned())
        .collect();
    let strips: Vec<Vec<DVec2>> = match all_bands.is_empty() {
        false => strips
            .iter()
            .map(|z| {
                // a rectangular loop gives up the whole of its side the strip
                // runs along, staying a rectangle (George 2026-11-29 sample:
                // the coil set back along the strip's full length, no notch
                // its rings would wind into)
                let (zlo, zhi) = z.iter().fold(
                    (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                    |(lo, hi), p| (lo.min(*p), hi.max(*p)),
                );
                let square_z = z.len() == 4 && rectilinear(z);
                let cut: Vec<Vec<DVec2>> = all_bands
                    .iter()
                    .filter_map(|b| clip_box(b, z))
                    .filter(|b| crate::polygon::signed_area2(b).abs() > 1e-4)
                    .map(|b| {
                        if !square_z {
                            return b;
                        }
                        let (lo, hi) = b.iter().fold(
                            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
                            |(lo, hi), p| (lo.min(*p), hi.max(*p)),
                        );
                        let (lo, hi) = if hi.x - lo.x < hi.y - lo.y {
                            (DVec2::new(lo.x, zlo.y), DVec2::new(hi.x, zhi.y))
                        } else {
                            (DVec2::new(zlo.x, lo.y), DVec2::new(zhi.x, hi.y))
                        };
                        vec![lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)]
                    })
                    .collect();
                if cut.is_empty() {
                    return z.clone();
                }
                let refs: Vec<&[DVec2]> = cut.iter().map(|c| &c[..]).collect();
                square_less(z, &refs)
                    .filter(|r| r.len() >= 3)
                    .unwrap_or_else(|| z.clone())
            })
            .collect(),
        true => strips,
    };
    let target = |part: &[DVec2]| {
        let k = strips.iter().position(|s| s.as_slice() == part);
        k.and_then(|k| plan.as_ref().and_then(|p| p.ends.get(k).copied().flatten()))
            .or(from)
    };
    let corner = |part: &[DVec2]| {
        target(part).map_or(0, |f| {
            (0..part.len())
                .min_by(|a, b| part[*a].distance(f).total_cmp(&part[*b].distance(f)))
                .unwrap_or(0)
        })
    };
    // the coil set out so that its pipes leave it towards the side they
    // come from: its last edge along the wall nearest, the return out
    // through the gap there beside the supply (George 2026-11-29: the
    // pipes in to the coil flow on into it, crossing none)
    let facing = |part: &[DVec2]| -> (Vec<DVec2>, usize) {
        let Some(f) = target(part) else {
            return (part.to_vec(), 0);
        };
        let near = |q: &[DVec2]| {
            (0..q.len())
                .min_by(|a, b| q[*a].distance(f).total_cmp(&q[*b].distance(f)))
                .unwrap_or(0)
        };
        let n = part.len();
        let c = near(part);
        let (prev, next) = (part[(c + n - 1) % n], part[(c + 1) % n]);
        if n == 4 && seg_dist(f, part[c], next) < seg_dist(f, prev, part[c]) - 1e-6 {
            let mut r = part.to_vec();
            r.reverse();
            let c = near(&r);
            (r, c)
        } else {
            (part.to_vec(), c)
        }
    };
    // a loop is one coil (George 2026-11-28); an L-shaped strip spiralled
    // whole, and only one that cannot be (a U) laid part by convex part,
    // so it is filled all over (George 2026-11-27)
    // each loop at its own spacing (George 2026-11-29)
    let lay_at = |t: f64| {
        move |z: &[DVec2], start: usize| -> Spiral {
            if matches!(u.layout, Layout::Spiral | Layout::SpiralLeading) {
                let sp = spiral(z, t, edge, start);
                let area = crate::polygon::signed_area2(z).abs() / 2.0;
                if sp.length >= 0.8 * area / t || convex_parts(z).len() < 2 {
                    return sp;
                }
                // the rings cannot fill it (round a notch): its smaller parts
                // a serpentine each, then on into the coil over the largest,
                // still one pipe
                let mut parts = convex_parts(z);
                parts.sort_by(|a, b| {
                    crate::polygon::signed_area2(b)
                        .abs()
                        .total_cmp(&crate::polygon::signed_area2(a).abs())
                });
                let main = parts.remove(0);
                let mut supply: Vec<DVec2> = vec![];
                let mut length = 0.0;
                let mut at = from;
                while !parts.is_empty() {
                    // the nearest part next
                    let k = (0..parts.len())
                        .min_by(|a, b| {
                            let d = |q: &Vec<DVec2>| {
                                at.map_or(0.0, |f| {
                                    q.iter().map(|p| p.distance(f)).fold(f64::MAX, f64::min)
                                })
                            };
                            d(&parts[*a]).total_cmp(&d(&parts[*b]))
                        })
                        .unwrap_or(0);
                    let p = parts.remove(k);
                    let mut s = meander_at(&p, t, edge, t / 2.0).supply;
                    if s.len() < 2 {
                        continue;
                    }
                    if let Some(f) = at {
                        if s[s.len() - 1].distance(f) < s[0].distance(f) {
                            s.reverse();
                        }
                    }
                    if let Some(&l) = supply.last() {
                        let c = square_corner(z, l, s[0]);
                        length += plen(&[l, c, s[0]]);
                        supply.push(c);
                    }
                    length += plen(&s);
                    at = s.last().copied();
                    supply.extend(s);
                }
                let coil = spiral(&main, t, edge, nearest(&main, at));
                if let (Some(&l), Some(&f)) = (supply.last(), coil.supply.first()) {
                    let c = square_corner(z, l, f);
                    length += plen(&[l, c, f]);
                    supply.push(c);
                }
                length += coil.length;
                supply.extend(coil.supply);
                return Spiral {
                    supply,
                    ret: coil.ret,
                    length,
                    more: vec![],
                    feed: None,
                };
            }
            let mut all = Spiral::default();
            for (k, part) in convex_parts(z).iter().enumerate() {
                let sp = match u.layout {
                    Layout::Spiral | Layout::SpiralLeading => spiral(part, t, edge, corner(part)),
                    // in and out at the corner the pipes come in by, so
                    // the leads cross none of its rows; a single meander
                    // the supply until half the pipe, the return on from
                    // there (George 2026-11-30: "preco je privodne skoro
                    // po celej ploche a krizuju sa vratne s privodnym")
                    Layout::Meander => {
                        split_half(meander_door(part, from, t, flip, &|o| meander(o, t, edge)))
                    }
                    Layout::DoubleMeander => oriented(part, from, &|o| double_meander(o, t, edge)),
                    Layout::Hidden => Spiral::default(),
                };
                all.length += sp.length;
                if k == 0 {
                    all.supply = sp.supply;
                    all.ret = sp.ret;
                } else {
                    all.more.push((sp.supply, true));
                    all.more.push((sp.ret, false));
                }
            }
            all
        }
    };
    // an edge zone set off from an edge (George 2026-11-28) runs through
    // every loop it lies in: each loop's coil laid closer there, the
    // loops as many as before
    let marked: Vec<(&Zone, f64)> = u.edges().filter(|(z, _)| z.mark.is_some()).collect();
    let through: Option<Vec<Spiral>> = (!marked.is_empty())
        .then(|| {
            strips
                .iter()
                .enumerate()
                .map(|(i, z)| {
                    let t = u.spacing_at(i);
                    if matches!(u.layout, Layout::Spiral | Layout::SpiralLeading) {
                        let (zf, c) = facing(z);
                        let sp = spiral_by(&zf, t, c, &|a, b, j| {
                            zoned_offset(a, b, j, t, edge, &marked)
                        });
                        let area = crate::polygon::signed_area2(z).abs() / 2.0;
                        if sp.length >= 0.8 * area / t {
                            return Some(sp);
                        }
                    }
                    loop_with_edges(z, &marked, t, edge, target(z), &lay_at(t))
                })
                .collect()
        })
        .flatten();
    let edges_in_loops = through.is_some();
    let mut out: Vec<Spiral> = match through {
        Some(v) => v,
        None => strips
            .iter()
            .enumerate()
            .map(|(i, z)| {
                let (zf, c) = facing(z);
                lay_at(u.spacing_at(i))(&zf, c)
            })
            .collect(),
    };
    // no pipe in a hole, nor the room's in an edge zone
    let cut: Vec<&Zone> = u
        .holes()
        .chain(
            u.edges()
                .filter(|e| !(edges_in_loops && e.0.mark.is_some()))
                .map(|e| e.0),
        )
        .collect();
    for z in cut {
        // the room's pipe stays out of the zone
        for sp in out.iter_mut() {
            let mut parts: Vec<(Vec<DVec2>, bool)> = vec![];
            for (p, s) in sp.pieces() {
                for q in outside(p, &z.outline) {
                    parts.push((q, s));
                }
            }
            let first = |s: bool, parts: &mut Vec<(Vec<DVec2>, bool)>| {
                parts
                    .iter()
                    .position(|x| x.1 == s)
                    .map(|i| parts.remove(i).0)
                    .unwrap_or_default()
            };
            sp.supply = first(true, &mut parts);
            sp.ret = first(false, &mut parts);
            sp.more = parts;
        }
    }
    for (z, t) in u
        .edges()
        .filter(|e| !(edges_in_loops && e.0.mark.is_some()))
    {
        // the zone's own, a meander at its spacing, in the loop it is in
        let m = meander(&z.outline, t, 0.0);
        let c = z.outline.iter().copied().sum::<DVec2>() / z.outline.len() as f64;
        let k = strips
            .iter()
            .position(|s| crate::polygon::contains(s, c))
            .unwrap_or(0);
        if let Some(sp) = out.get_mut(k) {
            sp.length += m.length;
            sp.more.push((m.supply, true));
            sp.more.push((m.ret, false));
        }
    }
    if let Some(pl) = &plan {
        for (sp, f) in out.iter_mut().zip(&pl.feeds) {
            sp.feed = f.clone();
        }
    }
    out.retain(|s| s.pieces().next().is_some());
    out
}

/// The pipes side by side in the floor, m (heatplan draws them so).
pub const PIPE_PITCH: f64 = 0.05;

/// The pipes' ways in a room from where they come in to each loop:
/// along the walls, the loops' farthest nearest the wall; the strips
/// they run in (yellow) and where each loop sets out.
struct LanePlan {
    bands: Vec<Vec<DVec2>>,
    ends: Vec<Option<DVec2>>,
    feeds: Vec<Option<[Vec<DVec2>; 2]>>,
}

/// The yellow strips the pipes to a room's loops run in along its walls
/// (George 2026-11-28: the loops keep out of them).
pub fn transit_bands(
    outline: &[DVec2],
    u: &Underfloor,
    from: Option<DVec2>,
    pass: &[Vec<DVec2>],
) -> Vec<Vec<DVec2>> {
    let edge = u.wall.filter(|w| *w > 0.0).unwrap_or(EDGE);
    let tidied = squared(tidy(outline, 0.05));
    let strips = split_zones(&tidied, u.loops.max(1) as usize, u.split.as_ref());
    from.and_then(|f| lanes(&tidied, &strips, f, edge, pass))
        .map(|p| p.bands)
        .unwrap_or_default()
}

fn lanes(
    outline: &[DVec2],
    strips: &[Vec<DVec2>],
    from: DVec2,
    edge: f64,
    pass: &[Vec<DVec2>],
) -> Option<LanePlan> {
    if outline.len() < 3 || !rectilinear(outline) {
        return None;
    }
    let mut o = outline.to_vec();
    if crate::polygon::signed_area2(&o) < 0.0 {
        o.reverse();
    }
    let n = o.len();
    let lens: Vec<f64> = (0..n).map(|i| o[i].distance(o[(i + 1) % n])).collect();
    let per: f64 = lens.iter().sum();
    let at = |s: f64| -> (DVec2, DVec2, usize) {
        let mut s = s.rem_euclid(per);
        for i in 0..n {
            if s <= lens[i] || i == n - 1 {
                let u = (o[(i + 1) % n] - o[i]).normalize_or_zero();
                return (o[i] + u * s.min(lens[i]), u.perp(), i);
            }
            s -= lens[i];
        }
        (o[0], DVec2::ZERO, 0)
    };
    // where they come in: the wall nearest
    let mut s0 = 0.0;
    let mut best = f64::MAX;
    let mut run = 0.0;
    for i in 0..n {
        let (a, b) = (o[i], o[(i + 1) % n]);
        let d = b - a;
        let t = ((from - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let q = a + d * t;
        if q.distance(from) < best {
            best = q.distance(from);
            s0 = run + lens[i] * t;
        }
        run += lens[i];
    }
    let strip_at = |s: f64| {
        let (p, nrm, _) = at(s);
        let q = p + nrm * (edge / 2.0).max(0.03);
        strips.iter().position(|z| crate::polygon::contains(z, q))
    };
    let k0 = strip_at(s0)?;
    let step = 0.02;
    let steps = (per / step) as usize;
    // each loop's way along the walls: how far and which way round
    let mut walks: Vec<Option<(f64, f64)>> = vec![None; strips.len()];
    #[allow(clippy::needless_range_loop)]
    for k in 0..strips.len() {
        let mut found: Vec<(f64, f64)> = vec![];
        for dir in [1.0, -1.0] {
            for i in 1..steps {
                let s = s0 + dir * step * i as f64;
                if k == k0 {
                    // its own: on to the room's corner or out of its strip
                    let (_, _, e) = at(s);
                    let (_, _, e0) = at(s - dir * step);
                    if e != e0 || strip_at(s) != Some(k0) {
                        found.push((dir, step * (i - 1) as f64));
                        break;
                    }
                } else if strip_at(s) == Some(k) {
                    // its edge exactly, short of the strip
                    let (mut lo, mut hi) = (step * (i - 1) as f64, step * i as f64);
                    for _ in 0..20 {
                        let m = (lo + hi) / 2.0;
                        if strip_at(s0 + dir * m) == Some(k) {
                            hi = m;
                        } else {
                            lo = m;
                        }
                    }
                    found.push((dir, lo));
                    break;
                }
            }
        }
        walks[k] = found
            .into_iter()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .filter(|w| k != k0 || w.1 > 0.6);
    }
    // the lanes: the farthest nearest the wall, each pair side by side
    let gap = edge / 2.0;
    let mut bands = vec![];
    let mut feeds: Vec<Option<[Vec<DVec2>; 2]>> = vec![None; strips.len()];
    let mut ends: Vec<Option<DVec2>> = vec![None; strips.len()];
    for dir in [1.0, -1.0] {
        let mut mine: Vec<(usize, f64)> = walks
            .iter()
            .enumerate()
            .filter_map(|(k, w)| w.filter(|w| w.0 == dir).map(|w| (k, w.1)))
            .collect();
        if mine.is_empty() {
            continue;
        }
        mine.sort_by(|a, b| b.1.total_cmp(&a.1));
        let path = |len: f64| -> Vec<DVec2> {
            let mut pts = vec![at(s0).0];
            let mut s = 0.0;
            // the corners on the way
            while s < len {
                let next = {
                    let (_, _, e) = at(s0 + dir * s);
                    let mut t = s;
                    loop {
                        t += step / 4.0;
                        if t >= len || at(s0 + dir * t).2 != e {
                            break t.min(len);
                        }
                    }
                };
                if next < len {
                    // the corner itself
                    let (_, _, e) = at(s0 + dir * s);
                    let c = if dir > 0.0 { o[(e + 1) % n] } else { o[e] };
                    pts.push(c);
                }
                s = next;
            }
            pts.push(at(s0 + dir * len).0);
            pts.dedup_by(|a, b| a.distance(*b) < 1e-6);
            pts
        };
        // in from the wall on the room's side: left going round anti-
        // clockwise, right the other way
        let inward = |pts: &[DVec2], d: f64| offset_open(pts, d * dir);
        // where other rooms' pipes pass along the same wall in their
        // strip, the lanes inside it: those pipes peel off to their
        // doorways in the wall without crossing these (George 2026-11-29)
        let wall = path(mine[0].1);
        let extra = pass
            .iter()
            .filter(|b| b.len() >= 3)
            .filter(|b| {
                let probe = inward(&wall, gap / 2.0);
                probe.windows(2).any(|w| {
                    w[0].distance(w[1]) > 0.1 && crate::polygon::contains(b, (w[0] + w[1]) / 2.0)
                })
            })
            .map(|b| {
                let area = crate::polygon::signed_area2(b).abs() / 2.0;
                let per: f64 = (0..b.len())
                    .map(|i| b[i].distance(b[(i + 1) % b.len()]))
                    .sum();
                2.0 * area / per.max(1e-9) + PIPE_PITCH / 2.0
            })
            .fold(0.0, f64::max);
        for (m, (k, len)) in mine.iter().enumerate() {
            let p = path(*len);
            let a = inward(&p, extra + gap + (2 * m) as f64 * PIPE_PITCH);
            let b = inward(&p, extra + gap + (2 * m + 1) as f64 * PIPE_PITCH);
            ends[*k] = b.last().copied();
            feeds[*k] = Some([a, b]);
        }
        let depth = extra + gap + (2 * mine.len()) as f64 * PIPE_PITCH;
        let mut band = inward(&wall, extra);
        let mut inner = inward(&wall, depth);
        inner.reverse();
        band.extend(inner);
        bands.push(band);
    }
    Some(LanePlan { bands, ends, feeds })
}

/// The open polyline `pts` moved `d` to its left, each corner mitred.
fn offset_open(pts: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    let dir = |i: usize| (pts[i + 1] - pts[i]).normalize_or_zero();
    (0..n)
        .map(|i| {
            let a = if i > 0 { dir(i - 1) } else { dir(0) };
            let b = if i + 1 < n { dir(i) } else { dir(n - 2) };
            let m = (a.perp() + b.perp()).normalize_or_zero();
            let c = m.dot(b.perp()).max(0.3);
            pts[i] + m * d / c
        })
        .collect()
}

/// `poly` clipped to the box round `by`.
fn clip_box(poly: &[DVec2], by: &[DVec2]) -> Option<Vec<DVec2>> {
    let lo = by.iter().fold(DVec2::splat(f64::MAX), |a, p| a.min(*p));
    let hi = by.iter().fold(DVec2::splat(f64::MIN), |a, p| a.max(*p));
    let mut out = poly.to_vec();
    for (ax, c, keep) in [
        (0, lo.x, 1.0),
        (0, hi.x, -1.0),
        (1, lo.y, 1.0),
        (1, hi.y, -1.0),
    ] {
        let src = std::mem::take(&mut out);
        for i in 0..src.len() {
            let (a, b) = (src[i], src[(i + 1) % src.len()]);
            let (ia, ib) = ((a[ax] - c) * keep >= -1e-9, (b[ax] - c) * keep >= -1e-9);
            if ia {
                out.push(a);
            }
            if ia != ib {
                out.push(a + (b - a) * ((c - a[ax]) / (b[ax] - a[ax])));
            }
        }
        if out.len() < 3 {
            return None;
        }
    }
    Some(clean(out))
}

/// How far ring `j` keeps off the edge `a`–`b`: along an edge zone's edge
/// its rings at the zone's spacing until the zone is filled, then on at
/// the room's; elsewhere at the room's spacing.
fn zoned_offset(a: DVec2, b: DVec2, j: usize, t: f64, edge: f64, marked: &[(&Zone, f64)]) -> f64 {
    let room = edge + j as f64 * t;
    let ab = b - a;
    if ab.length() < 1e-9 {
        return room;
    }
    let mid = (a + b) / 2.0;
    for (zone, tz) in marked {
        let Some([p, q, e]) = zone.mark else { continue };
        let pq = q - p;
        let l = pq.length();
        if l < 1e-9 || *tz <= 0.0 {
            continue;
        }
        let w = pq.perp_dot(e - p).abs() / l;
        // parallel to the dashed line, the zone's width off it, on the
        // edge's side, and alongside it
        let par = ab.normalize().perp_dot(pq / l).abs() < 0.05;
        let off = pq.perp_dot(mid - p) / l;
        let side = pq.perp_dot(e - p) / l;
        let s = (mid - p).dot(pq) / (l * l);
        if par && (off - side).abs() < 0.05 && off * side > 0.0 && (-0.05..=1.05).contains(&s) {
            let n = ((w - edge) / tz).round().max(1.0) as usize;
            return if j < n {
                edge + j as f64 * tz
            } else {
                edge + n as f64 * tz + (j - n) as f64 * t
            };
        }
    }
    room
}

/// One loop in strip `z` with the edge zones `marked` in it: a closer
/// serpentine in each zone's piece of the strip, then on into the coil
/// over the rest, as one pipe. `None` when the zones cannot be cut off the
/// strip along their dashed lines (the loop is then laid as before).
fn loop_with_edges(
    z: &[DVec2],
    marked: &[(&Zone, f64)],
    t: f64,
    edge: f64,
    from: Option<DVec2>,
    lay: &dyn Fn(&[DVec2], usize) -> Spiral,
) -> Option<Spiral> {
    let area = |q: &[DVec2]| crate::polygon::signed_area2(q).abs() / 2.0;
    let mut rest = z.to_vec();
    let mut pieces: Vec<(Vec<DVec2>, f64)> = vec![];
    for (zone, tz) in marked {
        let [a, b, e] = zone.mark?;
        let d = b - a;
        if d.length() < 1e-6 {
            return None;
        }
        for mut part in convex_parts(z) {
            if crate::polygon::signed_area2(&part) < 0.0 {
                part.reverse();
            }
            let pc = clip_convex(&zone.outline, &part);
            if pc.len() >= 3 && area(&pc) > 0.05 {
                pieces.push((pc, *tz));
            }
        }
        // what is left on the far side of the dashed line
        let (left, right) = halves(&rest, a, d);
        rest = if d.perp_dot(e - a) > 0.0 { right } else { left };
    }
    let cut: f64 = pieces.iter().map(|(p, _)| area(p)).sum();
    if pieces.is_empty() {
        return Some(lay(z, nearest(z, from)));
    }
    if ((area(z) - area(&rest)) - cut).abs() > 0.15 * cut + 0.1 {
        return None;
    }
    // the zones' serpentines first, from the manifold's side
    let mut supply: Vec<DVec2> = vec![];
    let mut length = 0.0;
    let mut at = from;
    for (p, tz) in &pieces {
        let mut s = meander_at(p, *tz, edge, tz / 2.0).supply;
        if s.len() < 2 {
            continue;
        }
        if let Some(f) = at {
            if s[s.len() - 1].distance(f) < s[0].distance(f) {
                s.reverse();
            }
        }
        length += plen(&s);
        if let Some(&l) = supply.last() {
            let c = square_corner(z, l, s[0]);
            length += plen(&[l, c, s[0]]);
            supply.push(c);
        }
        at = s.last().copied();
        supply.extend(s);
    }
    if rest.len() < 3 || area(&rest) < 0.3 {
        // no room left: the serpentine comes back along itself
        let mut ret = supply.clone();
        ret.reverse();
        let ret = offset(&ret, t / 2.0);
        length += plen(&ret);
        return Some(Spiral {
            supply,
            ret,
            length,
            more: vec![],
            feed: None,
        });
    }
    let coil = lay(&rest, nearest(&rest, at));
    if let (Some(&l), Some(&f)) = (supply.last(), coil.supply.first()) {
        let c = square_corner(z, l, f);
        length += plen(&[l, c, f]);
        supply.push(c);
    }
    length += coil.length;
    supply.extend(coil.supply);
    Some(Spiral {
        supply,
        ret: coil.ret,
        length,
        more: coil.more,
        feed: None,
    })
}

/// The movement joints between a room's loops: along the lines its
/// loops are split at, inside the room (STN EN 1264-4 4.2.2.9.4: a joint
/// never crosses a loop, only its connecting pipes, in a sleeve).
pub fn joints(outline: &[DVec2], u: &Underfloor) -> Vec<[DVec2; 2]> {
    let n = u.loops.max(1) as usize;
    if n < 2 || u.layout == Layout::Hidden {
        return vec![];
    }
    let tidied = squared(tidy(outline, 0.05));
    let (vertical, lines) = split_lines(&tidied, n, u.split.as_ref());
    let ax = usize::from(!vertical);
    let m = tidied.len();
    let mut out = vec![];
    for c in lines {
        // where the line crosses the outline, in pairs along it
        let mut xs: Vec<f64> = vec![];
        for i in 0..m {
            let (a, b) = (tidied[i], tidied[(i + 1) % m]);
            if (a[ax] - c) * (b[ax] - c) < 0.0
                || ((a[ax] - c).abs() < 1e-9 && (b[ax] - c).abs() > 1e-9)
            {
                let t = (c - a[ax]) / (b[ax] - a[ax]);
                xs.push(a[1 - ax] + (b[1 - ax] - a[1 - ax]) * t);
            }
        }
        xs.sort_by(f64::total_cmp);
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        for w in xs.chunks(2) {
            if let [lo, hi] = w {
                let at = |v: f64| {
                    if ax == 0 {
                        DVec2::new(c, v)
                    } else {
                        DVec2::new(v, c)
                    }
                };
                if hi - lo > 0.05 {
                    out.push([at(*lo), at(*hi)]);
                }
            }
        }
    }
    out
}

/// The corner a pipe from `a` to `b` turns at, square to the plan, the
/// way that keeps it in `z`.
fn square_corner(z: &[DVec2], a: DVec2, b: DVec2) -> DVec2 {
    let (p, q) = (DVec2::new(b.x, a.y), DVec2::new(a.x, b.y));
    let inside = |c: DVec2| {
        crate::polygon::contains(z, (a + c) / 2.0) && crate::polygon::contains(z, (c + b) / 2.0)
    };
    if inside(p) || !inside(q) {
        p
    } else {
        q
    }
}

/// `poly` less `holes` when all of them are square to the plan: the
/// largest piece left, as one outline; `None` otherwise.
pub fn square_less(poly: &[DVec2], holes: &[&[DVec2]]) -> Option<Vec<DVec2>> {
    let square = |q: &[DVec2]| {
        (0..q.len()).all(|i| {
            let d = q[(i + 1) % q.len()] - q[i];
            // as drawn: a few millimetres off is still square
            d.x.abs() < 0.005 || d.y.abs() < 0.005
        })
    };
    if !square(poly) || !holes.iter().all(|h| square(h)) {
        return None;
    }
    let mut xs: Vec<f64> = poly
        .iter()
        .chain(holes.iter().flat_map(|h| h.iter()))
        .map(|p| p.x)
        .collect();
    let mut ys: Vec<f64> = poly
        .iter()
        .chain(holes.iter().flat_map(|h| h.iter()))
        .map(|p| p.y)
        .collect();
    for v in [&mut xs, &mut ys] {
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.005);
    }
    let (nx, ny) = (xs.len(), ys.len());
    if nx < 2 || ny < 2 || nx * ny > 40_000 {
        return None;
    }
    let mut on = vec![false; (nx - 1) * (ny - 1)];
    for i in 0..nx - 1 {
        for j in 0..ny - 1 {
            let c = DVec2::new((xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0);
            on[i * (ny - 1) + j] = crate::polygon::contains(poly, c)
                && !holes.iter().any(|h| crate::polygon::contains(h, c));
        }
    }
    let cell = |i: isize, j: isize| {
        i >= 0
            && j >= 0
            && (i as usize) < nx - 1
            && (j as usize) < ny - 1
            && on[i as usize * (ny - 1) + j as usize]
    };
    // the cells' outline: an edge where a cell meets one that is off,
    // counter-clockwise round the cells, keyed by grid corners in order:
    // the same cells always give the same ring from the same corner (a
    // hash map began it anywhere, so coils changed when a mark was moved,
    // George 2026-11-29)
    let mut next: std::collections::BTreeMap<(usize, usize), Vec<(usize, usize)>> =
        Default::default();
    for i in 0..nx - 1 {
        for j in 0..ny - 1 {
            if !on[i * (ny - 1) + j] {
                continue;
            }
            let (ii, jj) = (i as isize, j as isize);
            if !cell(ii, jj - 1) {
                next.entry((i, j)).or_default().push((i + 1, j));
            }
            if !cell(ii + 1, jj) {
                next.entry((i + 1, j)).or_default().push((i + 1, j + 1));
            }
            if !cell(ii, jj + 1) {
                next.entry((i + 1, j + 1)).or_default().push((i, j + 1));
            }
            if !cell(ii - 1, jj) {
                next.entry((i, j + 1)).or_default().push((i, j));
            }
        }
    }
    let mut best: Option<Vec<DVec2>> = None;
    while let Some(&start) = next.keys().next() {
        let mut ring = vec![];
        let mut at = start;
        while let Some(v) = next.get_mut(&at) {
            let Some(to) = v.pop() else { break };
            if v.is_empty() {
                next.remove(&at);
            }
            ring.push(DVec2::new(xs[at.0], ys[at.1]));
            at = to;
            if at == start {
                break;
            }
        }
        let ring = clean(ring);
        if ring.len() >= 3 && crate::polygon::signed_area2(&ring) > 0.0 {
            let a = crate::polygon::signed_area2(&ring);
            if best
                .as_ref()
                .is_none_or(|b| a > crate::polygon::signed_area2(b))
            {
                best = Some(ring);
            }
        }
    }
    best
}

/// The corner of `part` nearest `f` (its first without one).
fn nearest(part: &[DVec2], f: Option<DVec2>) -> usize {
    f.map_or(0, |f| {
        (0..part.len())
            .min_by(|a, b| part[*a].distance(f).total_cmp(&part[*b].distance(f)))
            .unwrap_or(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(w: f64, h: f64) -> Vec<DVec2> {
        vec![
            DVec2::ZERO,
            DVec2::new(w, 0.0),
            DVec2::new(w, h),
            DVec2::new(0.0, h),
        ]
    }

    #[test]
    fn supply_and_return_lie_side_by_side_at_the_spacing() {
        let sp = spiral(&rect(4.0, 3.0), 0.15, 0.1, 0);
        assert!(sp.supply.len() > 10 && sp.ret.len() > 10);
        assert!((sp.supply[0] - DVec2::new(0.1, 0.1)).length() < 1e-9);
        assert!((sp.ret[sp.ret.len() - 1].x - 0.25).abs() < 1e-9);
        // the inside 3.8 × 2.8 m over 0.15 m
        let ideal = 3.8 * 2.8 / 0.15;
        assert!(
            sp.length > ideal * 0.85 && sp.length < ideal * 1.1,
            "{}",
            sp.length
        );
        // every stretch along an axis in a rectangular room
        for q in [&sp.supply[..sp.supply.len() - 1], &sp.ret[..]] {
            for w in q.windows(2) {
                let d = (w[1] - w[0]).abs();
                assert!(d.x.min(d.y) < 1e-6, "{w:?}");
            }
        }
        // setting out from another corner
        assert!((spiral(&rect(4.0, 3.0), 0.15, 0.1, 2).supply[0].x - 3.9).abs() < 1e-9);
    }

    #[test]
    fn loops_take_strips_across_the_longer_side() {
        let l = vec![
            DVec2::ZERO,
            DVec2::new(6.0, 0.0),
            DVec2::new(6.0, 2.0),
            DVec2::new(3.0, 2.0),
            DVec2::new(3.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        let z = zones(&l, 3);
        assert_eq!(z.len(), 3);
        let area = |q: &[DVec2]| crate::polygon::signed_area2(q).abs() / 2.0;
        assert!((z.iter().map(|q| area(q)).sum::<f64>() - area(&l)).abs() < 1e-9);
        assert_eq!(zones(&l, 1), vec![l.clone()]);
        let u = Underfloor {
            spacing: 0.2,
            loops: 2,
            ..Underfloor::default()
        };
        assert_eq!(loops(&rect(6.0, 4.0), &u).len(), 2);
        assert!(u.validate().is_ok());
        assert!(Underfloor { loops: 0, ..u }.validate().is_err());
    }

    #[test]
    fn a_coil_goes_round_a_hole_in_the_middle_of_the_room() {
        let r = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(5.0, 0.0),
            DVec2::new(5.0, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        let hole = vec![
            DVec2::new(2.0, 1.5),
            DVec2::new(3.0, 1.5),
            DVec2::new(3.0, 2.5),
            DVec2::new(2.0, 2.5),
        ];
        let u = Underfloor {
            spacing: 0.2,
            zones: vec![Zone {
                kind: ZoneKind::Hole,
                outline: hole.clone(),
                on: true,
                mark: None,
            }],
            ..Underfloor::default()
        };
        let ls = loops(&r, &u);
        assert_eq!(ls.len(), 1);
        let s = &ls[0];
        // no pipe in the hole, nor nearer it than the walls allow
        for p in s.supply.iter().chain(&s.ret) {
            let inside = p.x > 2.0 - EDGE + 1e-6
                && p.x < 3.0 + EDGE - 1e-6
                && p.y > 1.5 - EDGE + 1e-6
                && p.y < 2.5 + EDGE - 1e-6;
            assert!(!inside, "{p:?}");
        }
        // the floor round it filled: about its area over the spacing
        let area = 5.0 * 4.0 - 1.0;
        assert!(
            s.length > area / 0.2 * 0.8 && s.length < area / 0.2 * 1.2,
            "{}",
            s.length
        );
        // and the rings pass on both sides of it
        let across = |lo: f64, hi: f64| {
            s.supply
                .windows(2)
                .any(|w| (w[0].x - 2.5) * (w[1].x - 2.5) < 0.0 && w[0].y > lo && w[0].y < hi)
        };
        assert!(across(2.5, 4.0) && across(0.0, 1.5));
        // and the hole is wrapped: runs along its sides at the edge distance
        assert!(s
            .supply
            .iter()
            .chain(&s.ret)
            .any(|p| (p.y - (2.5 + EDGE)).abs() < 1e-6));
    }

    #[test]
    fn the_coil_keeps_the_makers_distance_off_the_walls() {
        let r = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 3.0),
            DVec2::new(0.0, 3.0),
        ];
        for w in [None, Some(0.15)] {
            let u = Underfloor {
                spacing: 0.2,
                wall: w,
                ..Underfloor::default()
            };
            let keep = w.unwrap_or(EDGE);
            let near = loops(&r, &u)
                .iter()
                .flat_map(|s| s.supply.iter().chain(&s.ret))
                .map(|p| p.x.min(p.y).min(4.0 - p.x).min(3.0 - p.y))
                .fold(f64::MAX, f64::min);
            assert!((near - keep).abs() < 1e-6, "{w:?}: {near}");
        }
    }

    #[test]
    fn a_loop_is_one_coil_in_an_l_shaped_room() {
        // a 5 × 8 room with a 2.3 × 1.4 bay and a centimetre's jog
        let l = vec![
            DVec2::new(5.0, 8.0),
            DVec2::new(0.0, 8.0),
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 0.01),
            DVec2::new(7.3, 0.01),
            DVec2::new(7.3, 1.4),
            DVec2::new(5.0, 1.4),
        ];
        assert_eq!(tidy(&l, 0.05).len(), 6);
        for n in 1..=3 {
            let u = Underfloor {
                spacing: 0.2,
                loops: n,
                ..Underfloor::default()
            };
            let ls = loops(&l, &u);
            assert_eq!(ls.len(), n as usize);
            let area = 5.0 * 8.0 + 2.3 * 1.39;
            let len: f64 = ls.iter().map(|s| s.length).sum();
            assert!(
                len > area / 0.2 * 0.8 && len < area / 0.2 * 1.15,
                "{n} {len}"
            );
            for s in &ls {
                assert!(s.more.is_empty(), "{n}: {} pieces", s.more.len() + 2);
            }
        }
    }

    #[test]
    fn an_edge_zone_runs_through_every_loop() {
        // 6 × 8, three loops across the 8 m, the edge zone along the
        // left wall in each of them
        let room = rect(6.0, 8.0);
        let edge = [DVec2::new(0.0, 0.0), DVec2::new(0.0, 8.0)];
        let mut u = Underfloor {
            spacing: 0.2,
            loops: 3,
            ..Underfloor::default()
        };
        let plain: f64 = loops(&room, &u).iter().map(|s| s.length).sum();
        u.zones = edge_zones(&room, &edge, false, 1.0, 0.1);
        let ls = loops(&room, &u);
        assert_eq!(ls.len(), 3);
        for s in &ls {
            assert!(s.more.is_empty());
            // the same coil goes on into the zone, only closer: its rows
            // there 0.1 m apart, the supply and the return in turn
            let mut xs: Vec<f64> = s
                .supply
                .iter()
                .chain(&s.ret)
                .map(|p| p.x)
                .filter(|x| *x < 0.65)
                .collect();
            xs.sort_by(f64::total_cmp);
            xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            assert!(xs.len() >= 6, "{xs:?}");
            for w in xs.windows(2) {
                assert!((w[1] - w[0] - 0.1).abs() < 1e-6, "{xs:?}");
            }
            // and away from it at the room's spacing
            let mut ys: Vec<f64> = s
                .supply
                .iter()
                .chain(&s.ret)
                .map(|p| p.x)
                .filter(|x| *x > 5.0)
                .collect();
            ys.sort_by(f64::total_cmp);
            ys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
            for w in ys.windows(2) {
                assert!((w[1] - w[0] - 0.2).abs() < 1e-6, "{ys:?}");
            }
        }
        let with: f64 = ls.iter().map(|s| s.length).sum();
        assert!(with > plain, "{plain} {with}");
    }

    #[test]
    fn an_l_shaped_room_is_laid_all_over() {
        // 6 × 6 less a 3 × 3 corner: 27 m²
        let l = vec![
            DVec2::ZERO,
            DVec2::new(6.0, 0.0),
            DVec2::new(6.0, 3.0),
            DVec2::new(3.0, 3.0),
            DVec2::new(3.0, 6.0),
            DVec2::new(0.0, 6.0),
        ];
        assert_eq!(convex_parts(&l).len(), 2, "{:?}", convex_parts(&l));

        for layout in [Layout::Spiral, Layout::Meander, Layout::DoubleMeander] {
            let u = Underfloor {
                spacing: 0.2,
                loops: 1,
                layout,
                ..Underfloor::default()
            };
            let len: f64 = loops(&l, &u).iter().map(|s| s.length).sum();
            assert!(
                len > 27.0 / 0.2 * 0.7 && len < 27.0 / 0.2 * 1.2,
                "{layout:?} {len}"
            );
        }
        // a hole takes its pipe away; not drawn, nothing
        let mut u = Underfloor {
            spacing: 0.2,
            ..Underfloor::default()
        };
        let full: f64 = loops(&rect(6.0, 4.0), &u).iter().map(|s| s.length).sum();
        u.zones.push(Zone {
            kind: ZoneKind::Hole,
            outline: vec![
                DVec2::new(1.0, 1.0),
                DVec2::new(3.0, 1.0),
                DVec2::new(3.0, 3.0),
                DVec2::new(1.0, 3.0),
            ],
            on: true,
            mark: None,
        });
        let holed = loops(&rect(6.0, 4.0), &u);
        for s in &holed {
            for (p, _) in s.pieces() {
                for w in p.windows(2) {
                    let m = (w[0] + w[1]) / 2.0;
                    assert!(!crate::polygon::contains(&u.zones[0].outline, m));
                }
            }
        }
        assert!(full > 0.0);
        u.layout = Layout::Hidden;
        assert!(loops(&rect(6.0, 4.0), &u).is_empty());
        // split by hand, vertically at x = 1
        let u = Underfloor {
            loops: 2,
            split: Some(Split {
                vertical: true,
                at: vec![1.0],
            }),
            ..Underfloor::default()
        };
        let z = split_zones(&rect(6.0, 4.0), 2, u.split.as_ref());
        let area = |q: &[DVec2]| crate::polygon::signed_area2(q).abs() / 2.0;
        assert!((area(&z[0]) - 4.0).abs() < 1e-9 && (area(&z[1]) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn an_edge_zone_set_off_from_an_edge() {
        let room = rect(6.0, 4.0);
        // along the bottom wall, 1 m wide, into the room
        let z = edge_zones(&room, &[DVec2::ZERO, DVec2::new(6.0, 0.0)], false, 1.0, 0.1);
        assert_eq!(z.len(), 1);
        assert!((z[0].area() - 6.0).abs() < 1e-9, "{}", z[0].area());
        let m = z[0].mark.unwrap();
        assert!((m[0].y - 1.0).abs() < 1e-9 && (m[1].y - 1.0).abs() < 1e-9);
        // drawn the other way round: still into the room
        let z = edge_zones(&room, &[DVec2::new(6.0, 0.0), DVec2::ZERO], false, 1.0, 0.1);
        assert!((z[0].area() - 6.0).abs() < 1e-9);
        // round a corner: two pieces, mitred, no overlap
        let l = [DVec2::new(0.0, 4.0), DVec2::ZERO, DVec2::new(6.0, 0.0)];
        let z = edge_zones(&room, &l, false, 1.0, 0.1);
        let a: f64 = z.iter().map(Zone::area).sum();
        assert_eq!(z.len(), 2);
        assert!((a - (4.0 + 6.0 - 1.0)).abs() < 1e-9, "{a}");
        // wider than the room: cut to it
        let z = edge_zones(&room, &[DVec2::ZERO, DVec2::new(6.0, 0.0)], false, 9.0, 0.1);
        assert!((z[0].area() - 24.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod hole_tests {
    use super::*;

    #[test]
    fn a_field_goes_round_its_holes_along_the_walls() {
        let room = vec![
            DVec2::new(0.31, 0.31),
            DVec2::new(2.3, 0.31),
            DVec2::new(2.3, 3.3),
            DVec2::new(0.31, 3.3),
        ];
        let units = vec![
            DVec2::new(0.31, 0.31),
            DVec2::new(4.29, 0.31),
            DVec2::new(4.29, 3.3),
            DVec2::new(3.69, 3.3),
            DVec2::new(3.69, 0.91),
            DVec2::new(0.31, 0.91),
        ];
        let fridge = vec![
            DVec2::new(0.31, 2.2),
            DVec2::new(2.11, 2.2),
            DVec2::new(2.11, 2.82),
            DVec2::new(0.31, 2.82),
        ];
        let left = square_less(&room, &[&units, &fridge]).unwrap();
        let area = crate::polygon::signed_area2(&left) / 2.0;
        let want = 1.99 * 2.39 - 1.8 * 0.62;
        assert!((area - want).abs() < 1e-6, "{area} {want} {left:?}");
        // the same every time: moving a mark lays the coils again, and
        // they must not change (George 2026-11-29)
        for _ in 0..50 {
            assert_eq!(square_less(&room, &[&units, &fridge]).unwrap(), left);
        }
    }

    #[test]
    fn the_pipes_to_the_far_loop_run_along_the_wall_through_a_strip_of_their_own() {
        // a bedroom of two loops side by side, the door at its top left
        // (George 2026-11-28, 1.11)
        let room = vec![
            DVec2::new(0.0, 0.0),
            DVec2::new(4.7, 0.0),
            DVec2::new(4.7, 4.0),
            DVec2::new(0.0, 4.0),
        ];
        let u = Underfloor {
            spacing: 0.13,
            loops: 2,
            layout: Layout::Spiral,
            ..Default::default()
        };
        let from = Some(DVec2::new(0.4, 3.8));
        let loops = loops_from(&room, &u, from);
        assert_eq!(loops.len(), 2);
        let bands = transit_bands(&room, &u, from, &[]);
        assert_eq!(bands.len(), 1, "{bands:?}");
        let band = &bands[0];
        // the far loop's pipes in it along the top wall
        let far = loops
            .iter()
            .find(|l| l.feed.is_some())
            .expect("a loop fed along the wall");
        let [a, b] = far.feed.clone().unwrap();
        for p in a.iter().chain(&b) {
            assert!(p.y > 3.8, "{p:?}");
        }
        // no pipe of either loop's coil in the strip
        for l in &loops {
            for (pts, _) in l.pieces() {
                for p in pts {
                    assert!(!crate::polygon::contains(band, *p), "{p:?} in {band:?}");
                }
            }
        }
    }

    #[test]
    fn a_coil_goes_round_a_unit_along_the_wall_as_one_spiral() {
        // the kitchen 1.03 of George's house: units along two walls and
        // the fridge off the third, a narrow strip left above it
        let room = vec![
            DVec2::new(0.31, 0.31),
            DVec2::new(4.29, 0.31),
            DVec2::new(4.29, 3.3),
            DVec2::new(0.31, 3.3),
        ];
        let units = vec![
            DVec2::new(0.31, 0.31),
            DVec2::new(4.29, 0.31),
            DVec2::new(4.29, 3.3),
            DVec2::new(3.69, 3.3),
            DVec2::new(3.69, 0.91),
            DVec2::new(0.31, 0.91),
        ];
        let fridge = vec![
            DVec2::new(0.31, 2.2),
            DVec2::new(2.11, 2.2),
            DVec2::new(2.11, 2.82),
            DVec2::new(0.31, 2.82),
        ];
        let field = square_less(&room, &[&units, &fridge]).unwrap();
        let t = 0.13;
        let sp = spiral(&field, t, EDGE, 0);
        let area = crate::polygon::signed_area2(&field).abs() / 2.0;
        // one coil filling it: about its area over the spacing
        assert!(sp.length >= 0.8 * area / t, "{} {}", sp.length, area / t);
        assert!(sp.more.is_empty());
        // its rings all inside, none over the fridge
        for p in sp.supply.iter().chain(&sp.ret) {
            assert!(
                !(p.x < 2.11 - 1e-6 && p.y > 2.2 + 1e-6 && p.y < 2.82 - 1e-6),
                "{p:?}"
            );
        }
    }
}
