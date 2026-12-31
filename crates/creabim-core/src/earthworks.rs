//! Earthworks, ported from PilonDesigner's `earthworks.ts`:
//!
//! - a **building pit** is dug to its bottom with sides sloping 1:n up
//!   to the ground. It only digs (George 2026-12-31): where the ground
//!   lies below its bottom it does nothing;
//! - **levelling** sets the ground at its height with slopes 1:n down or
//!   up to the ground round it: the ground changes for good, cut where it
//!   was higher and filled where it was lower, the pits under it with it,
//!   round the house and under its floor.
//!
//! The schedule of earthworks takes off topsoil stripping, the pit and
//! the cut of platforms, trenches under strip footings and pits under pad
//! footings, moving the spoil, back-fill, fill and what is left to take
//! away, with the item codes of the KROS/Cenkros earthworks (1xx) as a
//! guide. Volumes are the difference of the ground before and after, in
//! cells of 0.5 m.

use crate::footing::FootingKind;
use crate::polygon::contains;
use crate::site::{Site, SiteForm};
use crate::{members, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};

/// The cells volumes are summed over, metres.
pub const CELL: f64 = 0.5;

/// A terrain's surface, heights absolute (the model's z): its
/// triangulation through the spot heights, as drawn, so a volume is
/// worked out on the surface that is shown.
pub struct Ground {
    verts: Vec<DVec3>,
    tris: Vec<[usize; 3]>,
    /// Triangles by grid cell, to find the one under a point quickly.
    cells: Vec<Vec<usize>>,
    lo: DVec2,
    cell: f64,
    nx: usize,
    ny: usize,
    pub(crate) z: f64,
}

impl Ground {
    /// The ground of terrain `s` (none for other site elements).
    pub fn of(model: &Model, s: &Site) -> Option<Ground> {
        let SiteForm::Terrain {
            boundary,
            top,
            points,
            ..
        } = &s.form
        else {
            return None;
        };
        let z = members::elevation(model, s.level);
        let inside: Vec<DVec2> = points
            .iter()
            .map(|p| p.truncate())
            .filter(|p| contains(boundary, *p))
            .collect();
        let (v2, tris) = crate::site::tin(boundary, &inside);
        let controls = crate::site::controls(boundary, *top, points);
        let verts: Vec<DVec3> = v2
            .iter()
            .map(|p| p.extend(z + crate::site::surface_height(*top, &controls, *p)))
            .collect();
        let (lo, hi) = bounds(&v2);
        let span = (hi - lo).max(DVec2::splat(1e-6));
        let cell = (span.x * span.y / tris.len().max(1) as f64)
            .sqrt()
            .max(0.05)
            * 2.0;
        let nx = ((span.x / cell).ceil() as usize).max(1);
        let ny = ((span.y / cell).ceil() as usize).max(1);
        let mut cells = vec![vec![]; nx * ny];
        let at = |p: DVec2| {
            let q = (p - lo) / cell;
            ((q.x as usize).min(nx - 1), (q.y as usize).min(ny - 1))
        };
        for (k, t) in tris.iter().enumerate() {
            let pts = t.map(|i| v2[i]);
            let (a, b) = bounds(&pts);
            let ((x0, y0), (x1, y1)) = (at(a), at(b));
            for y in y0..=y1 {
                for x in x0..=x1 {
                    cells[y * nx + x].push(k);
                }
            }
        }
        Some(Ground {
            verts,
            tris,
            cells,
            lo,
            cell,
            nx,
            ny,
            z,
        })
    }

    /// Its height at `p`, absolute; none outside it.
    pub fn at(&self, p: DVec2) -> Option<f64> {
        let q = (p - self.lo) / self.cell;
        if q.x < 0.0 || q.y < 0.0 {
            return None;
        }
        let (x, y) = (q.x as usize, q.y as usize);
        if x >= self.nx || y >= self.ny {
            return None;
        }
        for &k in &self.cells[y * self.nx + x] {
            let [a, b, c] = self.tris[k].map(|i| self.verts[i]);
            let (a2, b2, c2) = (a.truncate(), b.truncate(), c.truncate());
            let d = (b2 - a2).perp_dot(c2 - a2);
            if d.abs() < 1e-18 {
                continue;
            }
            let u = (p - a2).perp_dot(c2 - a2) / d;
            let v = (b2 - a2).perp_dot(p - a2) / d;
            if u >= -1e-9 && v >= -1e-9 && u + v <= 1.0 + 1e-9 {
                return Some(a.z + u * (b.z - a.z) + v * (c.z - a.z));
            }
        }
        None
    }
}

/// An earthwork's numbers: its outline, height (absolute), slope 1:n,
/// whether a pit, whether levelling only fills pits up to the ground as
/// it was, and topsoil depth.
#[derive(Clone, Debug, PartialEq)]
pub struct Work {
    pub outline: Vec<DVec2>,
    pub z: f64,
    pub slope: f64,
    pub pit: bool,
    pub to_ground: bool,
    pub topsoil: f64,
}

impl Work {
    pub fn of(model: &Model, s: &Site) -> Option<Work> {
        let SiteForm::Earthwork {
            boundary,
            bottom,
            slope,
            pit,
            to_ground,
            topsoil,
            ..
        } = &s.form
        else {
            return None;
        };
        Some(Work {
            outline: boundary.clone(),
            z: members::elevation(model, s.level) + bottom,
            slope: *slope,
            pit: *pit,
            to_ground: *to_ground && !*pit,
            topsoil: *topsoil,
        })
    }
}

/// Points round an outline, at most `step` apart, each with its outward
/// direction (at a corner, between its two sides').
pub fn rim(pts: &[DVec2], step: f64) -> Vec<(DVec2, DVec2)> {
    let n = pts.len();
    let ccw = crate::polygon::signed_area2(pts) > 0.0;
    let out_of = |u: DVec2| {
        if ccw {
            DVec2::new(u.y, -u.x)
        } else {
            DVec2::new(-u.y, u.x)
        }
    };
    let mut out = vec![];
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let l = a.distance(b);
        if l < 1e-9 {
            continue;
        }
        let u = (b - a) / l;
        let nrm = out_of(u);
        let prev = pts[(i + n - 1) % n];
        let np = out_of((a - prev).normalize_or_zero());
        out.push((a, (nrm + np).normalize_or(nrm)));
        let k = (l / step).ceil().max(1.0) as usize;
        for j in 1..k {
            out.push((a + u * (l * j as f64 / k as f64), nrm));
        }
    }
    out
}

/// The top edge of an earthwork's slopes: from each rim point, outwards
/// to where the slope 1:n from its height meets the ground. (rim point,
/// top point, ground height there.)
pub fn slope_ring(w: &Work, g: &Ground) -> Vec<(DVec2, DVec2, f64)> {
    let n = w.slope.max(0.0);
    rim(&w.outline, 1.0)
        .into_iter()
        .map(|(q, dir)| {
            let mut s = 0.0;
            let mut zt = g.at(q).unwrap_or(w.z);
            // a pit's sides only rise to ground above its bottom, and
            // filling up to the ground leaves it as it was
            if n > 0.0 && !w.to_ground && !(w.pit && zt <= w.z) {
                while s < 40.0 {
                    let t = q + dir * s;
                    let Some(zo) = g.at(t) else {
                        break;
                    };
                    zt = zo;
                    if (zo - w.z).abs() <= s / n + 1e-6 {
                        break;
                    }
                    s += 0.1;
                }
            }
            (q, q + dir * s, zt)
        })
        .collect()
}

/// A terrain's spot heights (its level's) after the levelling on it: the
/// points under a levelled place and its slopes give way to its rim,
/// its slopes' top edge and a grid on its top.
pub fn edited_points(model: &Model, terrain: &Site) -> Option<Vec<DVec3>> {
    let SiteForm::Terrain {
        boundary, points, ..
    } = &terrain.form
    else {
        return None;
    };
    let g = Ground::of(model, terrain)?;
    let works: Vec<Work> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => Work::of(model, s),
            _ => None,
        })
        .filter(|w| !w.pit && !w.to_ground && w.outline.iter().any(|p| contains(boundary, *p)))
        .collect();
    if works.is_empty() {
        return None;
    }
    let lz = g.z;
    let mut pts = points.clone();
    for w in &works {
        let ring = slope_ring(w, &g);
        let outer: Vec<DVec2> = ring.iter().map(|r| r.1).collect();
        pts.retain(|b| {
            let p = b.truncate();
            !contains(&w.outline, p) && !(outer.len() > 2 && contains(&outer, p))
        });
        for (q, top, zt) in &ring {
            pts.push(q.extend(w.z - lz));
            if top.distance(*q) > 0.05 {
                pts.push(top.extend(zt - lz));
            }
        }
        let (lo, hi) = bounds(&w.outline);
        let mut x = lo.x + 2.0;
        while x < hi.x - 1.0 {
            let mut y = lo.y + 2.0;
            while y < hi.y - 1.0 {
                let p = DVec2::new(x, y);
                if contains(&w.outline, p) {
                    pts.push(p.extend(w.z - lz));
                }
                y += 3.0;
            }
            x += 3.0;
        }
    }
    Some(pts)
}

fn bounds(pts: &[DVec2]) -> (DVec2, DVec2) {
    pts.iter().fold(
        (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    )
}

/// How far `q` is from `w`'s outline; 0 inside it.
fn off(w: &Work, q: DVec2) -> f64 {
    if contains(&w.outline, q) {
        return 0.0;
    }
    let n = w.outline.len();
    (0..n)
        .map(|i| crate::footing::segment_distance(q, w.outline[i], w.outline[(i + 1) % n]))
        .fold(f64::INFINITY, f64::min)
}

/// A pit's surface at `q`: its bottom inside it, its slopes 1:n up to the
/// ground round it, never above the ground.
fn pit_surface(w: &Work, g: &Ground, q: DVec2) -> Option<f64> {
    let zo = g.at(q)?;
    let d = off(w, q);
    if d <= 0.0 {
        return Some(zo.min(w.z));
    }
    if w.slope <= 0.0 {
        return Some(zo);
    }
    Some(zo.min(w.z + d / w.slope))
}

/// The lowest ground, absolute, under an outline: what a pit's bottom has
/// to lie below to dig all over. None off every terrain.
pub fn lowest_ground(model: &Model, outline: &[DVec2]) -> Option<f64> {
    let t = model.iter().find_map(|e| match &e.kind {
        ElementKind::Site(s) if matches!(s.form, SiteForm::Terrain { .. }) => Some(s),
        _ => None,
    })?;
    let g = Ground::of(model, t)?;
    let rim = rim(outline, 1.0).into_iter().filter_map(|p| g.at(p.0));
    let inner = g
        .verts
        .iter()
        .filter(|v| contains(outline, v.truncate()))
        .map(|v| v.z);
    rim.chain(inner).min_by(f64::total_cmp)
}

/// Do two outlines overlap in plan?
pub fn touch(a: &[DVec2], b: &[DVec2]) -> bool {
    let cross = |p: DVec2, q: DVec2, r: DVec2, s: DVec2| {
        let side = |a: DVec2, b: DVec2, c: DVec2| (b - a).perp_dot(c - a);
        side(p, q, r) * side(p, q, s) < 0.0 && side(r, s, p) * side(r, s, q) < 0.0
    };
    a.iter().any(|p| contains(b, *p))
        || b.iter().any(|p| contains(a, *p))
        || (0..a.len()).any(|i| {
            (0..b.len()).any(|j| cross(a[i], a[(i + 1) % a.len()], b[j], b[(j + 1) % b.len()]))
        })
}

/// The order levelling is filled in: the highest first, its slopes lying
/// under the lower ones beside it, filling up to the ground last.
pub fn fill_order(works: &[&Work]) -> Vec<usize> {
    let mut k: Vec<usize> = (0..works.len()).filter(|i| !works[*i].pit).collect();
    k.sort_by(|a, b| {
        let (a, b) = (works[*a], works[*b]);
        a.to_ground.cmp(&b.to_ground).then(b.z.total_cmp(&a.z))
    });
    k
}

/// What is filled over one point: from the ground as dug up, each piece
/// the index of the earthwork that fills it, from and to which height.
struct Column {
    /// The ground as it was.
    ground: f64,
    pieces: Vec<(usize, f64, f64)>,
}

/// An earthwork with a pit's own fill (outside, under the floor), kept
/// from projects before 2026-12-31.
struct Filled {
    work: Work,
    own: (bool, bool),
}

/// The fill over `q`, `floors` the house's floors on the ground (outline,
/// underside) and `last` the finished ground.
fn column(
    works: &[Filled],
    order: &[usize],
    g: &Ground,
    last: Option<f64>,
    floors: &[(Vec<DVec2>, f64)],
    q: DVec2,
) -> Option<Column> {
    let zo = g.at(q)?;
    let mut cur = zo;
    for f in works.iter().filter(|f| f.work.pit) {
        cur = cur.min(pit_surface(&f.work, g, q)?);
    }
    let dug = cur;
    let floor = floors
        .iter()
        .filter(|f| contains(&f.0, q))
        .map(|f| f.1)
        .fold(f64::INFINITY, f64::min);
    let mut pieces = vec![];
    let mut fill = |k: usize, top: f64, cur: &mut f64| {
        if top > *cur + 1e-9 {
            pieces.push((k, *cur, top));
            *cur = top;
        }
    };
    // a pit's own fill, up to the finished ground
    for (k, f) in works.iter().enumerate().filter(|(_, f)| f.work.pit) {
        let mine = pit_surface(&f.work, g, q)? < zo - 1e-9;
        let done = last.unwrap_or(zo);
        if mine && floor.is_finite() && f.own.1 {
            fill(k, floor.min(done), &mut cur);
        } else if mine && !floor.is_finite() && f.own.0 {
            fill(k, done, &mut cur);
        }
    }
    for &k in order {
        let w = &works[k].work;
        let d = off(w, q);
        let top = if floor.is_finite() {
            // under the floor: up to its underside, inside the outline
            match (d <= 0.0, w.to_ground) {
                (false, _) => continue,
                (_, true) => floor.min(zo),
                (_, false) => floor,
            }
        } else if d <= 0.0 {
            if w.to_ground {
                zo
            } else {
                w.z
            }
        } else {
            let slope = |s: f64| {
                if w.slope > 0.0 {
                    d / w.slope * s
                } else {
                    s * 1e9
                }
            };
            // a pit it reaches into is filled whole, but for what others
            // level themselves
            let pit = dug < zo - 1e-9
                && works.iter().any(|p| {
                    p.work.pit
                        && touch(&p.work.outline, &w.outline)
                        && pit_surface(&p.work, g, q).is_some_and(|z| z < zo - 1e-9)
                })
                && !order
                    .iter()
                    .any(|o| *o != k && contains(&works[*o].work.outline, q));
            match (w.to_ground, pit) {
                (true, true) => zo,
                (true, false) => continue,
                (false, true) => zo.min(w.z + slope(1.0)).max(w.z - slope(1.0)),
                (false, false) => w.z - slope(1.0),
            }
        };
        fill(k, top, &mut cur);
    }
    Some(Column { ground: zo, pieces })
}

/// The house's bodies a fill goes round: its footings and the straight
/// walls standing below ±0,000 + 0,5 m, each its plan, underside and top.
fn bodies(model: &Model) -> Vec<(Vec<DVec2>, f64, f64)> {
    let mut out = vec![];
    let strips = crate::footing::strip_outlines(model);
    let joins = crate::wall_joins(model);
    for e in model.iter() {
        match &e.kind {
            ElementKind::Footing(f) if f.kind != FootingKind::Pile => {
                let top = f.top(model);
                for o in crate::footing::outlines(model, e, Some(&strips)) {
                    if o.len() > 2 {
                        out.push((o, top - f.thickness, top));
                    }
                }
            }
            ElementKind::Wall(w) if !w.is_arc() => {
                let z = crate::walls::base_z(model, w);
                if z < 0.5 {
                    let o = joins.get(&e.id).cloned().unwrap_or_default().footprint(w);
                    out.push((o.to_vec(), z, f64::INFINITY));
                }
            }
            _ => {}
        }
    }
    out
}

/// Calls `f` for the middle of every cell of side `cell` inside `region`.
fn cells(region: &[DVec2], cell: f64, mut f: impl FnMut(DVec2)) {
    let (lo, hi) = bounds(region);
    let mut x = lo.x + cell / 2.0;
    while x < hi.x {
        let mut y = lo.y + cell / 2.0;
        while y < hi.y {
            let q = DVec2::new(x, y);
            if contains(region, q) {
                f(q);
            }
            y += cell;
        }
        x += cell;
    }
}

/// The ground as dug: the terrain as it was, less every pit and what the
/// levelling cuts. What is filled comes after and is not in it.
pub struct Dug {
    ground: Option<Ground>,
    works: Vec<(ElementId, Work)>,
}

impl Dug {
    pub fn of(model: &Model) -> Dug {
        let ground = model.iter().find_map(|e| match &e.kind {
            ElementKind::Site(s) => Ground::of(model, s),
            _ => None,
        });
        let works = model
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Site(s) => Some((e.id, Work::of(model, s)?)),
                _ => None,
            })
            .filter(|(_, w)| !w.to_ground)
            .collect();
        Dug { ground, works }
    }

    /// The same with the building pits alone: the levelling comes after
    /// the footings.
    pub fn pits_only(mut self) -> Dug {
        self.works.retain(|(_, w)| w.pit);
        self
    }

    /// The terrain as it was at `q`; none off it.
    pub fn before(&self, q: DVec2) -> Option<f64> {
        self.ground.as_ref()?.at(q)
    }

    /// The ground as dug at `q`.
    pub fn at(&self, q: DVec2) -> Option<f64> {
        let g = self.ground.as_ref()?;
        self.works
            .iter()
            .filter_map(|(_, w)| pit_surface(w, g, q))
            .fold(g.at(q), |a, z| Some(a.map_or(z, |a| a.min(z))))
    }

    /// Is the ground dug deeper than it was at `q`?
    pub fn is_dug(&self, q: DVec2) -> bool {
        matches!((self.before(q), self.at(q)), (Some(a), Some(b)) if b < a - 1e-3)
    }

    /// The building pits.
    pub fn pits(&self) -> impl Iterator<Item = (ElementId, &Work)> {
        self.works
            .iter()
            .filter(|w| w.1.pit)
            .map(|(id, w)| (*id, w))
    }
}

/// A trench or a shaft dug for one piece of a footing: its walls straight
/// up along the footing, its bottom the footing's underside.
#[derive(Clone, Debug, PartialEq)]
pub struct Trench {
    pub id: ElementId,
    pub kind: FootingKind,
    pub outline: Vec<DVec2>,
    /// Its bottom, absolute.
    pub bottom: f64,
    /// Its mean depth from the ground as dug; 0 when nothing is dug.
    pub depth: f64,
}

/// What is dug for the footings, from the ground as it was, a pit's bottom
/// or the ground cut down, whichever is lowest (without a terrain from
/// 150 below ±0,000).
pub fn trenches(model: &Model) -> Vec<Trench> {
    let dug = Dug::of(model);
    let strips = crate::footing::strip_outlines(model);
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Footing(f) = &e.kind else {
            continue;
        };
        let bottom = f.top(model) - f.thickness;
        for o in crate::footing::outlines(model, e, Some(&strips)) {
            if o.len() < 3 {
                continue;
            }
            let (mut n, mut deep) = (0, 0.0);
            cells(&o, 0.1, |q| {
                n += 1;
                deep += (dug.at(q).unwrap_or(-0.15) - bottom).max(0.0);
            });
            out.push(Trench {
                id: e.id,
                kind: f.kind,
                outline: o,
                bottom,
                depth: deep / n.max(1) as f64,
            });
        }
    }
    out
}

/// One earthwork taken off.
#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub id: ElementId,
    pub pit: bool,
    /// Its outline's area, and the area within its slopes' top edge.
    pub area: f64,
    pub top_area: f64,
    pub cut: f64,
    pub fill: f64,
    pub backfill: f64,
    pub topsoil: f64,
    /// Of the fill, what takes the stripped topsoil's place.
    pub regained: f64,
}

/// A line of the schedule of earthworks.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: &'static str,
    /// The KROS/Cenkros item code, a guide: the estimate picks the item by
    /// the soil class, the width dug and the haul.
    pub code: &'static str,
    pub text: &'static str,
    pub unit: &'static str,
    pub qty: f64,
    /// How it was worked out.
    pub calc: &'static str,
    pub ids: Vec<ElementId>,
}

/// The schedule of earthworks of a model: its rows, and each earthwork.
pub fn schedule(model: &Model) -> (Vec<Row>, Vec<Taken>) {
    let terrain = model.iter().find_map(|e| match &e.kind {
        ElementKind::Site(s) if matches!(s.form, SiteForm::Terrain { .. }) => Some(s),
        _ => None,
    });
    let works: Vec<(ElementId, Filled)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Site(s) => {
                let work = Work::of(model, s)?;
                let own = match &s.form {
                    SiteForm::Earthwork {
                        pit: true,
                        fill,
                        fill_under,
                        ..
                    } => (!fill.is_empty(), !fill_under.is_empty()),
                    _ => (false, false),
                };
                Some((e.id, Filled { work, own }))
            }
            _ => None,
        })
        .collect();
    let orig = terrain.and_then(|t| Ground::of(model, t));
    let fin = terrain.and_then(|t| {
        let mut t = t.clone();
        if let (Some(p), SiteForm::Terrain { points, .. }) = (edited_points(model, &t), &mut t.form)
        {
            *points = p;
        }
        Ground::of(model, &t)
    });
    let surf = |q: DVec2| fin.as_ref().and_then(|g| g.at(q));
    // the building's underground: slabs on levels at ±0,000 + 0.5 or below
    let under: Vec<(Vec<DVec2>, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Slab(s) => {
                let z = members::elevation(model, s.level);
                (z <= 0.5 && s.boundary.len() > 2)
                    .then(|| (s.boundary.clone(), z + s.top_offset - s.thickness))
            }
            _ => None,
        })
        .collect();
    let mut taken: Vec<Taken> = vec![];
    let (mut topsoil, mut pit_cut, mut backfill, mut grade_cut, mut grade_fill) =
        (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut pit_ids, mut grade_ids, mut back_ids) = (vec![], vec![], vec![]);
    if let Some(g) = &orig {
        let refs: Vec<&Work> = works.iter().map(|w| &w.1.work).collect();
        let order = fill_order(&refs);
        let mut region = vec![];
        // the pits first, then the levelling, each from the ground as
        // those before it left it: no soil is counted twice
        let mut turn: Vec<usize> = (0..works.len()).filter(|k| refs[*k].pit).collect();
        turn.extend(&order);
        let mut found: Vec<(usize, Taken)> = vec![];
        for (n, &k) in turn.iter().enumerate() {
            let (id, w) = (works[k].0, refs[k]);
            let ring = slope_ring(w, g);
            let top: Vec<DVec2> = ring.iter().map(|r| r.1).collect();
            let reach = if top.len() > 2 {
                top
            } else {
                w.outline.clone()
            };
            let mut t = Taken {
                id,
                pit: w.pit,
                area: crate::polygon::signed_area2(&w.outline).abs() / 2.0,
                top_area: crate::polygon::signed_area2(&reach).abs() / 2.0,
                cut: 0.0,
                fill: 0.0,
                backfill: 0.0,
                topsoil: 0.0,
                regained: 0.0,
            };
            let m2 = CELL * CELL;
            if !w.to_ground {
                cells(&reach, CELL, |q| {
                    let after = if w.pit { pit_surface(w, g, q) } else { surf(q) };
                    let (Some(zo), Some(zn)) = (g.at(q), after) else {
                        return;
                    };
                    let before = turn[..n]
                        .iter()
                        .filter(|p| refs[**p].pit)
                        .filter_map(|p| pit_surface(refs[*p], g, q))
                        .fold(zo, f64::min);
                    let deep = (before - zn).max(0.0);
                    // topsoil lies only where nothing was dug yet
                    let whole = before > zo - 1e-9;
                    let ts = if !whole {
                        0.0
                    } else if w.pit {
                        w.topsoil.min(deep)
                    } else if (zn - zo).abs() > 1e-6 {
                        w.topsoil
                    } else {
                        0.0
                    };
                    t.topsoil += ts * m2;
                    t.cut += (deep - ts).max(0.0) * m2;
                    t.regained += (zn - (zo - ts)).clamp(0.0, ts) * m2;
                });
            }
            topsoil += t.topsoil;
            if w.pit {
                pit_cut += t.cut;
                pit_ids.push(id);
            } else {
                grade_cut += t.cut;
                grade_ids.push(id);
            }
            region.extend(reach);
            found.push((k, t));
        }
        found.sort_by_key(|f| f.0);
        taken = found.into_iter().map(|f| f.1).collect();
        // the fill: the pits' up to the ground as it was, and above it,
        // less the house's footings and walls in it
        if works
            .iter()
            .any(|w| !w.1.work.pit || w.1.own.0 || w.1.own.1)
            && !region.is_empty()
        {
            let (lo, hi) = bounds(&region);
            let all: Vec<Filled> = works.into_iter().map(|w| w.1).collect();
            let at = |q: DVec2| column(&all, &order, g, surf(q), &under, q);
            let mut add = |k: usize, zo: f64, a: f64, b: f64, m2: f64| {
                taken[k].backfill += (b.min(zo) - a).max(0.0) * m2;
                taken[k].fill += (b - a.max(zo)).max(0.0) * m2;
            };
            cells(&crate::polygon::rectangle(lo, hi), CELL, |q| {
                for (c, (k, a, b)) in at(q)
                    .iter()
                    .flat_map(|c| c.pieces.iter().map(move |p| (c, *p)))
                {
                    add(k, c.ground, a, b, CELL * CELL);
                }
            });
            // a strip is narrower than the cells: its own, finer
            const FINE: f64 = 0.1;
            for (o, z0, z1) in bodies(model) {
                let m2 = crate::polygon::signed_area2(&o).abs() / 2.0;
                let mut n = 0;
                let mut parts = vec![];
                cells(&o, FINE, |q| {
                    n += 1;
                    if let Some(c) = at(q) {
                        for (k, a, b) in &c.pieces {
                            let (a, b) = (a.max(z0), b.min(z1));
                            if b > a {
                                parts.push((*k, c.ground, a, b));
                            }
                        }
                    }
                });
                for (k, zo, a, b) in parts {
                    add(k, zo, a, b, -m2 / n as f64);
                }
            }
            for t in taken.iter_mut() {
                // the pit's stripped topsoil is spread again on its own
                let own = if t.pit { t.topsoil } else { 0.0 };
                t.backfill = (t.backfill - own).max(0.0);
                t.fill = t.fill.max(0.0) + t.regained;
                backfill += t.backfill;
                grade_fill += t.fill;
                if t.backfill > 0.0 {
                    back_ids.push(t.id);
                }
            }
        }
    }
    // trenches and pits under footings: from the ground (the pit's bottom
    // or the levelled ground; else 150 below ±0,000) to their underside
    let (mut strip_v, mut pad_v) = (0.0, 0.0);
    let (mut strip_ids, mut pad_ids) = (vec![], vec![]);
    for t in trenches(model) {
        let v = crate::polygon::signed_area2(&t.outline).abs() / 2.0 * t.depth;
        match t.kind {
            FootingKind::Strip => {
                strip_v += v;
                strip_ids.push(t.id);
            }
            FootingKind::Pad => {
                pad_v += v;
                pad_ids.push(t.id);
            }
            // a pile is bored, not dug out
            FootingKind::Pile => {}
        }
    }
    strip_ids.dedup();
    let mut rows = vec![];
    let all: Vec<ElementId> = pit_ids.iter().chain(&grade_ids).copied().collect();
    let mut row = |key, code, text, unit, qty: f64, calc, ids: Vec<ElementId>| {
        // nothing that would read 0,000
        if qty >= 5e-4 {
            rows.push(Row {
                key,
                code,
                text,
                unit,
                qty: (qty * 1000.0).round() / 1000.0,
                calc,
                ids,
            });
        }
    };
    row(
        "topsoil",
        "121101101",
        "Removing topsoil, moved to heaps within 100 m",
        "m3",
        topsoil,
        "area within the top edge × topsoil depth",
        all.clone(),
    );
    row(
        "cut",
        "122201101",
        "Cut, unsupported, in soil class 3",
        "m3",
        grade_cut,
        "ground before (as dug) − levelled ground (cells 0.5 m)",
        grade_ids.clone(),
    );
    row(
        "pit",
        "131201101",
        "Excavating an unsupported pit in soil class 3 (slopes as designed)",
        "m3",
        pit_cut,
        "ground − the pit's bottom and slopes (cells 0.5 m)",
        pit_ids.clone(),
    );
    row(
        "trenches",
        "132201101",
        "Excavating trenches up to 600 mm wide in soil class 3: strip footings",
        "m3",
        strip_v,
        "footings' plan × depth from the ground to their underside",
        strip_ids,
    );
    row(
        "shafts",
        "133201101",
        "Excavating unsupported shafts in soil class 3: pad footings",
        "m3",
        pad_v,
        "footings' plan × depth from the ground to their underside",
        pad_ids,
    );
    let dug = topsoil + pit_cut + grade_cut + strip_v + pad_v;
    row(
        "move",
        "162201102",
        "Moving spoil of soil classes 1 to 4 (to a stockpile)",
        "m3",
        dug,
        "all that is dug",
        vec![],
    );
    row(
        "backfill",
        "174101001",
        "Back-filling pits, shafts, trenches and round buildings, compacted",
        "m3",
        backfill,
        "the pits filled again − the building's underground",
        back_ids,
    );
    row(
        "fill",
        "171101101",
        "Placing fill in embankments, spread and compacted",
        "m3",
        grade_fill,
        "levelled ground − ground before − the building in it",
        grade_ids,
    );
    let away = dug - backfill - grade_fill - topsoil;
    row(
        "haul",
        "162701105",
        "Moving surplus spoil to a tip, distance as designed",
        "m3",
        away,
        "dug − back-fill − fill − topsoil (kept to spread again)",
        vec![],
    );
    row(
        "tip",
        "171201201",
        "Placing spoil on a tip",
        "m3",
        away,
        "as hauled",
        vec![],
    );
    (rows, taken)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, Model};

    fn level(m: &Model) -> ElementId {
        m.iter()
            .find(|e| matches!(&e.kind, ElementKind::Level(l) if l.elevation == 0.0))
            .unwrap()
            .id
    }

    fn square(c: f64, r: f64) -> Vec<DVec2> {
        crate::polygon::rectangle(DVec2::splat(c - r), DVec2::splat(c + r))
    }

    fn with(m: &Model, sites: Vec<Site>) -> Model {
        Model::from_elements(
            m.iter()
                .filter(|e| !matches!(e.kind, ElementKind::Site(_)))
                .cloned()
                .chain(
                    sites
                        .into_iter()
                        .map(|s| Element::new("x", ElementKind::Site(s))),
                ),
        )
        .unwrap()
    }

    #[test]
    fn a_pit_in_flat_ground_is_its_prism_and_slopes() {
        let m0 = crate::sample::sample_house();
        let l = level(&m0);
        let ground = Site::terrain(l, square(0.0, 30.0), 0.0, 0.5);
        // 10 × 10 m, 2 m deep, sides 1:1
        let pit = Site::earthwork(l, square(0.0, 5.0), -2.0, 1.0, true);
        let m = with(&m0, vec![ground, pit]);
        let (rows, taken) = schedule(&m);
        let t = &taken[0];
        // a frustum: 2 m deep, 10 m square at the bottom, 14 m at the top
        let exact = 2.0 / 3.0 * (100.0 + 196.0 + (100.0f64 * 196.0).sqrt());
        assert!((t.cut - exact).abs() / exact < 0.05, "{} vs {exact}", t.cut);
        assert!((t.top_area - 196.0).abs() < 10.0, "{}", t.top_area);
        assert!(rows.iter().any(|r| r.key == "pit"));
        assert!(rows.iter().any(|r| r.key == "haul"));
    }

    #[test]
    fn a_platform_cuts_where_the_ground_was_higher_and_changes_it() {
        let m0 = crate::sample::sample_house();
        let l = level(&m0);
        let mut ground = Site::terrain(l, square(0.0, 30.0), 1.0, 0.5);
        if let SiteForm::Terrain { points, .. } = &mut ground.form {
            // ground 1 m up everywhere
            for p in square(0.0, 30.0) {
                points.push(p.extend(1.0));
            }
        }
        let plat = Site::earthwork(l, square(0.0, 5.0), 0.0, 2.0, false);
        let m = with(&m0, vec![ground.clone(), plat]);
        let (rows, taken) = schedule(&m);
        assert!(taken[0].cut > 100.0 && taken[0].fill < 1.0, "{taken:?}");
        assert!(rows.iter().any(|r| r.key == "cut"));
        let pts = edited_points(&m, &ground).unwrap();
        assert!(pts
            .iter()
            .any(|p| p.truncate().length() < 3.0 && p.z.abs() < 1e-9));
    }

    #[test]
    fn a_pit_above_low_ground_digs_and_fills_nothing() {
        let m0 = crate::sample::sample_house();
        let l = level(&m0);
        // the pit's bottom a metre above the ground
        let ground = Site::terrain(l, square(60.0, 30.0), -2.0, 0.5);
        let m = with(
            &m0,
            vec![
                ground.clone(),
                Site::earthwork(l, square(60.0, 5.0), -1.0, 1.0, true),
            ],
        );
        let (rows, taken) = schedule(&m);
        let t = &taken[0];
        assert_eq!((t.cut, t.fill, t.backfill), (0.0, 0.0, 0.0), "{t:?}");
        assert!((t.top_area - t.area).abs() < 1e-6, "{t:?}");
        assert!(!rows.iter().any(|r| r.key == "backfill" || r.key == "fill"));
        assert!(edited_points(&m, &ground).is_none());
    }

    #[test]
    fn only_levelling_fills_a_pit_and_above_the_ground() {
        let m0 = crate::sample::sample_house();
        let l = level(&m0);
        let ground = Site::terrain(l, square(60.0, 30.0), -0.5, 0.5);
        let pit = Site::earthwork(l, square(60.0, 5.0), -1.5, 1.0, true);
        let (rows, dug) = schedule(&with(&m0, vec![ground.clone(), pit.clone()]));
        assert!(!rows.iter().any(|r| r.key == "backfill"));
        let hole = dug[0].cut;
        // levelled 0,3 m above the ground, over the pit's bottom only: the
        // pit is filled whole, its slopes too
        let level_at = |to_ground: bool| {
            let mut s = Site::earthwork(l, square(60.0, 5.0), -0.2, 1.0, false);
            if let SiteForm::Earthwork { to_ground: t, .. } = &mut s.form {
                *t = to_ground;
            }
            schedule(&with(&m0, vec![ground.clone(), pit.clone(), s])).1
        };
        let t = level_at(false);
        assert_eq!((t[0].fill, t[0].backfill), (0.0, 0.0));
        assert!((t[1].backfill - hole).abs() < 0.02 * hole, "{t:?}");
        // a frustum 0,3 m high, 10 m at the top and 10,6 m at the foot
        let exact = 0.3 / 3.0 * (100.0 + 112.36 + (100.0f64 * 112.36).sqrt());
        assert!((t[1].fill - exact).abs() < 0.08 * exact, "{t:?} {exact}");
        // up to the ground as it was: the pit alone
        let t = level_at(true);
        assert!((t[1].backfill - hole).abs() < 0.02 * hole, "{t:?}");
        assert!(t[1].fill < 1e-6, "{t:?}");
    }

    #[test]
    fn overlapping_works_count_no_soil_twice() {
        let m0 = crate::sample::sample_house();
        let l = level(&m0);
        let soil = |mut s: Site| {
            if let SiteForm::Earthwork { topsoil, .. } = &mut s.form {
                *topsoil = 0.2;
            }
            s
        };
        let ground = Site::terrain(l, square(60.0, 30.0), 0.0, 0.5);
        let pit = |z: f64| soil(Site::earthwork(l, square(60.0, 5.0), z, 0.0, true));
        // the same pit twice, and levelled 0,5 m down over it
        let down = soil(Site::earthwork(l, square(60.0, 10.0), -0.5, 0.0, false));
        let m = with(&m0, vec![ground.clone(), pit(-1.0), pit(-1.0), down]);
        let (_, t) = schedule(&m);
        assert!(
            (t[0].cut - 80.0).abs() < 0.5 && (t[0].topsoil - 20.0).abs() < 0.2,
            "{t:?}"
        );
        assert_eq!((t[1].cut, t[1].topsoil), (0.0, 0.0), "{t:?}");
        // 400 − 100 m² round the pit: 0,2 of topsoil, 0,3 of soil
        assert!((t[2].topsoil - 60.0).abs() < 1.5, "{t:?}");
        assert!((t[2].cut - 90.0).abs() < 2.5, "{t:?}");
        // raised 0,3 m: the stripped topsoil's place is filled as well
        let up = soil(Site::earthwork(l, square(60.0, 10.0), 0.3, 0.0, false));
        let (_, t) = schedule(&with(&m0, vec![ground, up]));
        assert!((t[0].fill - 200.0).abs() < 4.0, "{t:?}");
    }

    #[test]
    fn a_trench_is_dug_from_the_ground_not_from_the_fill_put_on_later() {
        let m0 = crate::sample::sample_house();
        let l = level(&m0);
        // a strip 6 × 0,5 m, its underside at −1,2
        let strip: crate::Footing = serde_json::from_value(serde_json::json!({
            "level": l, "kind": "Strip", "start": [57.0, 60.0], "end": [63.0, 60.0],
            "rotation": 0.0, "width": 0.5, "length": 0.0, "thickness": 0.5,
            "below": 0.0, "material": null, "base_offset": -1.2,
        }))
        .unwrap();
        let mut m0 = m0;
        crate::Transaction::new("t")
            .insert(Element::new("Pás", ElementKind::Footing(strip)))
            .apply(&mut m0)
            .unwrap();
        let trenches = |sites: Vec<Site>| {
            let (rows, _) = schedule(&with(&m0, sites));
            rows.iter()
                .filter(|r| r.key == "trenches" || r.key == "shafts")
                .map(|r| r.qty)
                .sum::<f64>()
        };
        let ground = Site::terrain(l, square(60.0, 40.0), -0.3, 0.5);
        let up = Site::earthwork(l, square(60.0, 30.0), -0.05, 1.0, false);
        let before = trenches(vec![ground.clone()]);
        // 3 m² × 0,9 m
        assert!((before - 2.7).abs() < 1e-3, "{before}");
        assert!((trenches(vec![ground, up]) - before).abs() < 1e-6);
    }
}
