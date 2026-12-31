use crate::TriMesh;
use creabim_core::walls::TopProfile;
use creabim_core::{Opening, Wall, WallEnds};
use glam::{DVec2, DVec3};

/// Rectangles in wall-local coordinates: `u` along the wall, `v` up from its base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
}

impl Cut {
    pub fn of(o: &Opening, wall: &Wall) -> Option<Cut> {
        let c = Cut {
            u0: o.offset.max(0.0),
            u1: (o.offset + o.width).min(wall.length()),
            v0: o.sill.max(0.0),
            v1: (o.sill + o.height).min(wall.height),
        };
        (c.u1 > c.u0 + 1e-9 && c.v1 > c.v0 + 1e-9).then_some(c)
    }

    fn contains(&self, u: f64, v: f64) -> bool {
        u > self.u0 && u < self.u1 && v > self.v0 && v < self.v1
    }
}

/// An opening whose head is not level: its cut and its top and bottom
/// edges along the wall, `u` along it, `v` up from its base.
struct Shaped {
    cut: Cut,
    shape: creabim_core::headshape::Profile,
    offset: f64,
    sill: f64,
}

impl Shaped {
    /// The hole's bottom and top at `u`.
    fn at(&self, u: f64) -> (f64, f64) {
        let x = u - self.offset;
        let v = |y: f64| (self.sill + y).clamp(self.cut.v0, self.cut.v1);
        (v(self.shape.bottom_at(x)), v(self.shape.top_at(x)))
    }

    fn edges(&self) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
        [&self.shape.top, &self.shape.bottom]
            .into_iter()
            .flat_map(|l| l.windows(2).map(|w| (w[0], w[1])))
            .map(|(a, b)| {
                let o = DVec2::new(self.offset, self.sill);
                (a + o, b + o)
            })
    }
}

/// What is left of a grid cell: all of it, nothing, or what a shaped
/// opening's edges leave below (its hole's bottom at the cell's two sides)
/// and above (its top).
#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Solid,
    Void,
    Part([f64; 2], [f64; 2]),
}

/// Build a closed solid for a straight wall with openings.
///
/// The wall face is split into a grid at every opening edge; each grid cell is
/// either solid or void. Solid cells get front and back faces, and every
/// boundary between a solid cell and void (or the wall's outer edge) gets a
/// side face, so ends, top, bottom and opening reveals all come out closed.
/// `ends` mitres or trims the two ends where the wall joins its neighbours
/// and leaves out the gaps where walls cross it; with `top`, the top
/// follows the undersides it is attached to instead of being level.
pub fn wall_mesh(
    wall: &Wall,
    base_z: f64,
    openings: &[&Opening],
    ends: &WallEnds,
    top: Option<&TopProfile>,
) -> TriMesh {
    let t = wall.thickness / 2.0;
    wall_layer_mesh(wall, base_z, openings, ends, top, (-t, t), false, [0.0; 2])
}

/// One layer of a layered wall as a closed solid: the part of the wall
/// between `band.0` and `band.1` across it (left positive), its ends on
/// the wall's end lines, or past them for a `core` layer that runs on,
/// and `ext` past them (start, end) where its ends were moved by hand.
#[allow(clippy::too_many_arguments)]
pub fn wall_layer_mesh(
    wall: &Wall,
    base_z: f64,
    openings: &[&Opening],
    ends: &WallEnds,
    top: Option<&TopProfile>,
    band: (f64, f64),
    core: bool,
    ext: [f64; 2],
) -> TriMesh {
    wall_layer_mesh_v(wall, base_z, openings, ends, top, band, core, ext, [0.0; 2])
}

/// [`wall_layer_mesh`], its bottom run down `vext[0]` past the wall's base
/// and its top up `vext[1]` past the wall's top (A7-10; negative stops
/// short).
#[allow(clippy::too_many_arguments)]
pub fn wall_layer_mesh_v(
    wall: &Wall,
    base_z: f64,
    openings: &[&Opening],
    ends: &WallEnds,
    top: Option<&TopProfile>,
    band: (f64, f64),
    core: bool,
    ext: [f64; 2],
    vext: [f64; 2],
) -> TriMesh {
    let len = wall.length();
    let h = wall.height;
    // a round penetration cuts its square a little wider, and the
    // corners between it and the circle are filled back (never thinner
    // than that, so a section through its middle stays whole)
    // a niche cuts only its depth in from one face: where it takes all
    // of this layer it is a hole in it, where part, the layer is split
    // across at its back
    let (lo, hi) = band;
    let mut ws = vec![lo, hi];
    let mut niches: Vec<(Cut, f64, f64)> = vec![];
    let mut whole: Vec<Cut> = vec![];
    let recess = openings
        .iter()
        .filter_map(|o| Some((Cut::of(o, wall)?, o.niche_span(wall)?)));
    // and a sliding door's pocket, inside the wall
    let pockets = openings.iter().flat_map(|o| {
        o.pocket_voids(wall).into_iter().map(|v| {
            let c = Cut {
                u0: v.u.0,
                u1: v.u.1,
                v0: v.v.0,
                v1: v.v.1,
            };
            (c, v.s)
        })
    });
    for (c, (s0, s1)) in recess.chain(pockets) {
        let (a, b) = (s0.max(lo), s1.min(hi));
        if b <= a + 1e-9 {
            continue;
        }
        if a <= lo + 1e-9 && b >= hi - 1e-9 {
            whole.push(c);
        } else {
            ws.extend([a, b]);
            niches.push((c, a, b));
        }
    }
    let cuts: Vec<Cut> = openings
        .iter()
        .filter(|o| !o.is_niche() && o.profile().is_none())
        .filter_map(|o| {
            let c = Cut::of(o, wall)?;
            Some(if crate::opening::cuts_round(o, wall) {
                let e = crate::opening::ROUND_CLEAR;
                Cut {
                    u0: c.u0 - e,
                    u1: c.u1 + e,
                    v0: c.v0 - e,
                    v1: c.v1 + e,
                }
            } else {
                c
            })
        })
        .chain(whole)
        .collect();

    let shaped: Vec<Shaped> = openings
        .iter()
        .filter_map(|o| {
            Some(Shaped {
                cut: Cut::of(o, wall)?,
                shape: o.profile_on(wall)?,
                offset: o.offset,
                sill: o.sill,
            })
        })
        .collect();

    let mut us = vec![0.0, len];
    // a curved wall bends at even steps round its arc (MU40), clear of the
    // reveals of its openings, which are parallel to one another
    let edges: Vec<(f64, f64)> = cuts
        .iter()
        .chain(niches.iter().map(|n| &n.0))
        .chain(shaped.iter().map(|s| &s.cut))
        .map(|c| (c.u0, c.u1))
        .collect();
    us.extend(ends.bends(wall, &edges));
    let mut vs = vec![0.0, h];
    for c in cuts
        .iter()
        .chain(niches.iter().map(|n| &n.0))
        .chain(shaped.iter().map(|s| &s.cut))
    {
        us.extend([c.u0, c.u1]);
        vs.extend([c.v0, c.v1]);
    }
    for s in &shaped {
        // where the head starts, and its corners
        let sides = [s.at(s.cut.u0).1, s.at(s.cut.u1).1];
        vs.push(sides[0].min(sides[1]));
        us.extend(
            s.edges()
                .map(|(a, _)| a.x)
                .filter(|u| *u > s.cut.u0 && *u < s.cut.u1),
        );
    }
    for g in &ends.gaps {
        us.extend([g.lo_mid(), g.hi_mid()]);
    }
    if let Some(top) = top {
        // where the top bends over a ridge or steps at an eave
        // each break twice, a millimetre apart: where the top changes
        // height it steps, not slopes (MU20)
        us.extend(
            top.breaks(wall.start, wall.end)
                .into_iter()
                .flat_map(|k| [k * len - 0.001, k * len + 0.001])
                .filter(|u| *u > 0.0 && *u < len),
        );
    }
    let sort = |xs: &mut Vec<f64>| {
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    };
    sort(&mut vs);
    sort(&mut ws);
    for s in &shaped {
        // and where it crosses the grid's level lines, so a cell is cut
        // through its two sides and never through its top or bottom
        for (a, b) in s.edges() {
            for v in &vs {
                let t = (v - a.y) / (b.y - a.y);
                let u = a.x + (b.x - a.x) * t;
                if t > 0.0 && t < 1.0 && u > s.cut.u0 && u < s.cut.u1 {
                    us.push(u);
                }
            }
        }
    }
    sort(&mut us);

    let (ni, nj, nk) = (us.len() - 1, vs.len() - 1, ws.len() - 1);
    let whole_cell = |i: isize, j: isize, k: isize| -> bool {
        if i < 0 || j < 0 || k < 0 || i as usize >= ni || j as usize >= nj || k as usize >= nk {
            return false;
        }
        let (i, j, k) = (i as usize, j as usize, k as usize);
        let (u, v) = ((us[i] + us[i + 1]) / 2.0, (vs[j] + vs[j + 1]) / 2.0);
        let w = (ws[k] + ws[k + 1]) / 2.0;
        !ends.in_gap(u)
            && !cuts.iter().any(|c| c.contains(u, v))
            && !niches
                .iter()
                .any(|(c, a, b)| c.contains(u, v) && w > *a && w < *b)
    };
    let cell = |i: isize, j: isize, k: isize| -> Cell {
        if !whole_cell(i, j, k) {
            return Cell::Void;
        }
        let (i, j) = (i as usize, j as usize);
        let (ua, ub, va, vb) = (us[i], us[i + 1], vs[j], vs[j + 1]);
        let Some(s) = shaped
            .iter()
            .find(|s| s.cut.contains((ua + ub) / 2.0, (va + vb) / 2.0))
        else {
            return Cell::Solid;
        };
        // a hair off a grid line is on it
        let on = |v: f64| {
            if v < va + 1e-7 {
                va
            } else if v > vb - 1e-7 {
                vb
            } else {
                v
            }
        };
        let (a, b) = (s.at(ua), s.at(ub));
        let (lo, hi) = ([on(a.0), on(b.0)], [on(a.1), on(b.1)]);
        if lo == [va; 2] && hi == [vb; 2] {
            Cell::Void
        } else if lo == [vb; 2] || hi == [va; 2] {
            Cell::Solid
        } else {
            Cell::Part(lo, hi)
        }
    };
    // the hole in a cell's side: at its near end (0) or its far one (1)
    let hole = |c: Cell, j: isize, end: usize| -> (f64, f64) {
        match c {
            Cell::Solid => (0.0, 0.0),
            Cell::Void => (vs[j as usize], vs[j as usize + 1]),
            Cell::Part(lo, hi) => (lo[end], hi[end]),
        }
    };
    // does a cell's solid reach its top, its bottom?
    let to_top = |c: Cell, j: isize| match c {
        Cell::Solid => true,
        Cell::Void => false,
        Cell::Part(_, hi) => hi != [vs[j as usize + 1]; 2],
    };
    let to_bottom = |c: Cell, j: isize| match c {
        Cell::Solid => true,
        Cell::Void => false,
        Cell::Part(lo, _) => lo != [vs[j as usize]; 2],
    };

    let d = wall.direction();
    let n2 = d.perp();
    let z0 = base_z + wall.base_offset;
    // an attached top comes down no lower than the heads of openings
    let floor = vs[vs.len().saturating_sub(2)].max(0.0) + 0.01;
    let own = wall.shape.as_deref();
    let (own_top, own_base) = (
        own.is_some_and(|s| !s.top.is_empty()),
        own.is_some_and(|s| !s.base.is_empty()),
    );
    let lean = top.and_then(|t| t.lean);
    let place = |u: f64, w: f64, end_w: f64| -> DVec2 {
        // the end grid lines and gap sides follow the joins; a curved
        // wall is laid round its arc
        if wall.is_arc() {
            // over a shaped head in one, square to the opening as its reveals
            let over = shaped.iter().map(|s| s.cut).find(|c| {
                u > c.u0 + 1e-9
                    && u < c.u1 - 1e-9
                    && !edges
                        .iter()
                        .any(|e| (u - e.0).abs() < 1e-9 || (u - e.1).abs() < 1e-9)
            });
            match over {
                Some(c) => wall.beside_opening(c.u0, c.u1, u - (c.u0 + c.u1) / 2.0, w),
                None => ends.lay(wall, u, w, core, ext, &edges),
            }
        } else {
            let u = ends.place_layer(wall, u, end_w, core, ext);
            wall.start + d * u + n2 * w
        }
    };
    let height = |xy: DVec2, v: f64| -> f64 {
        let z = match top {
            // a base standing on a sloped slab follows its top (George
            // 2026-12-10); off the slab it stays at its own height
            Some(t) if v <= 1e-9 && !t.base.is_empty() => t.base_at(xy).unwrap_or(z0),
            Some(t) if v >= h - 1e-9 => {
                // an end running into a joined wall, just past the ceiling
                // or roof it is held to, keeps that height rather than
                // rising for a few centimetres (MU20)
                let near = [0.0, 0.05, -0.05, 0.1, -0.1, 0.2, -0.2, 0.3, -0.3]
                    .iter()
                    .filter_map(|o| t.z_at(xy + d * *o))
                    .next();
                // its own outline is as drawn
                let floor = if own_top { 0.0 } else { floor.min(h) };
                near.map_or(z0 + h, |z| z.max(z0 + floor))
            }
            // between its own base and top: a window's head or sill goes
            // on past where the wall is lower
            Some(t) if own_top || own_base => {
                let mut z = z0 + v;
                if own_top {
                    z = t.z_at(xy).map_or(z, |top| z.min(top));
                }
                if own_base {
                    z = t.base_at(xy).map_or(z, |base| z.max(base));
                }
                z
            }
            _ => z0 + v,
        };
        // a layer run on past the base or the top, or stopped short
        if v <= 1e-9 {
            z - vext[0]
        } else if v >= h - 1e-9 {
            z + vext[1]
        } else {
            z
        }
    };
    let p = |u: f64, v: f64, w: f64| -> DVec3 {
        let Some(l) = lean else {
            let xy = place(u, w, w);
            return xy.extend(height(xy, v));
        };
        // it stands over another place at each height, and its height is
        // of the place it is over
        let mitred = l.mitred[usize::from(u > len / 2.0)];
        let mut up = v;
        let mut xy = DVec2::ZERO;
        for _ in 0..8 {
            let s = l.at(w, up);
            xy = place(u, s, if mitred { s } else { w });
            up = height(xy, v) - z0;
        }
        xy.extend(z0 + up)
    };
    // a leaning wall's faces are shaded as they lie
    let faced = |q: &[DVec3; 4], n: DVec3| -> DVec3 {
        if lean.is_none() {
            return n;
        }
        let m = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or(n);
        if m.dot(n) < 0.0 {
            -m
        } else {
            m
        }
    };
    let along = DVec3::new(d.x, d.y, 0.0);
    let across = DVec3::new(n2.x, n2.y, 0.0);

    let mut m = TriMesh::default();
    for i in 0..ni as isize {
        for j in 0..nj as isize {
            for k in 0..nk as isize {
                let here = cell(i, j, k);
                if here == Cell::Void {
                    continue;
                }
                let (ua, ub) = (us[i as usize], us[i as usize + 1]);
                let (va, vb) = (vs[j as usize], vs[j as usize + 1]);
                let (lo, hi) = (ws[k as usize], ws[k as usize + 1]);
                // on a curve, the faces turn with it
                let (along, across) = if wall.is_arc() {
                    let t = wall.tangent_at((ua + ub) / 2.0);
                    (DVec3::new(t.x, t.y, 0.0), DVec3::new(-t.y, t.x, 0.0))
                } else {
                    (along, across)
                };
                // its faces: whole, or what a shaped opening leaves of it
                let fronts: Vec<[(f64, f64); 4]> = match here {
                    Cell::Part(lo, hi) => [([va; 2], lo), (hi, [vb; 2])]
                        .into_iter()
                        .filter(|(a, b)| a != b)
                        .map(|(a, b)| [(ua, a[0]), (ub, a[1]), (ub, b[1]), (ua, b[0])])
                        .collect(),
                    _ => vec![[(ua, va), (ub, va), (ub, vb), (ua, vb)]],
                };
                for (next, w, n) in [(k + 1, hi, across), (k - 1, lo, -across)] {
                    if cell(i, j, next) != Cell::Void {
                        continue;
                    }
                    for f in &fronts {
                        let q = f.map(|(u, v)| p(u, v, w));
                        face(&mut m, q, faced(&q, n));
                    }
                }
                for (next, u, end, out) in [(i - 1, ua, 0, -along), (i + 1, ub, 1, along)] {
                    // where this side is solid and the next one is not
                    let (a, b) = hole(cell(next, j, k), j, 1 - end);
                    let (c, d) = hole(here, j, end);
                    let pieces = if d - c < 1e-9 {
                        [(a, b), (0.0, 0.0)]
                    } else {
                        [(a, b.min(c)), (a.max(d), b)]
                    };
                    for (v0, v1) in pieces.into_iter().filter(|(a, b)| b - a > 1e-9) {
                        m.add_quad(
                            [p(u, v0, lo), p(u, v0, hi), p(u, v1, hi), p(u, v1, lo)],
                            end_normal(p(u, v0, lo), p(u, v0, hi), out),
                        );
                    }
                }
                if let Cell::Part(below, above) = here {
                    // the opening's own edge: its bottom facing up, its
                    // head facing down
                    for (e, up, there) in [
                        (below, 1.0, below != [va; 2]),
                        (above, -1.0, above != [vb; 2]),
                    ] {
                        if there {
                            let n = DVec3::Z * (ub - ua) - along * (e[1] - e[0]);
                            m.add_quad(
                                [
                                    p(ua, e[0], lo),
                                    p(ub, e[1], lo),
                                    p(ub, e[1], hi),
                                    p(ua, e[0], hi),
                                ],
                                n * up,
                            );
                        }
                    }
                }
                if to_bottom(here, j) && (j == 0 || !to_top(cell(i, j - 1, k), j - 1)) {
                    m.add_quad(
                        [p(ua, va, lo), p(ub, va, lo), p(ub, va, hi), p(ua, va, hi)],
                        -DVec3::Z,
                    );
                }
                if to_top(here, j) && (j + 1 == nj as isize || !to_bottom(cell(i, j + 1, k), j + 1))
                {
                    let q = [p(ua, vb, lo), p(ub, vb, lo), p(ub, vb, hi), p(ua, vb, hi)];
                    // an attached top slopes: shade it as it lies
                    let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or(DVec3::Z);
                    m.add_quad(q, if n.z < 0.0 { -n } else { n });
                }
            }
        }
    }
    m
}

/// What stands in a leaning wall (a window, its reveals), drawn as in a
/// plumb one, put where the wall is at each height; `z0` is its base.
pub fn lean_mesh(m: &mut TriMesh, w: &Wall, lean: &creabim_core::wallshape::Lean, z0: f64) {
    let (d, n) = (w.direction(), w.direction().perp());
    for p in &mut m.positions {
        let q = DVec2::new(f64::from(p[0]), f64::from(p[1])) - w.start;
        let s = q.dot(n);
        let at = w.start + d * q.dot(d) + n * lean.at(s, f64::from(p[2]) - z0);
        *p = [at.x as f32, at.y as f32, p[2]];
    }
    for t in m.indices.chunks_exact(3) {
        let [a, b, c] =
            [t[0], t[1], t[2]].map(|i| glam::Vec3::from(m.positions[i as usize]).as_dvec3());
        let f = (b - a).cross(c - a).normalize_or_zero().as_vec3();
        for i in t {
            let was = glam::Vec3::from(m.normals[*i as usize]);
            if f != glam::Vec3::ZERO && was.dot(f) > 0.5 {
                m.normals[*i as usize] = f.into();
            }
        }
    }
}

/// A flat four-sided face, or a three-sided one where two of its corners
/// meet.
fn face(m: &mut TriMesh, q: [DVec3; 4], normal: DVec3) {
    let mut c: Vec<DVec3> = Vec::with_capacity(4);
    for v in q {
        if c.iter().all(|x| x.distance(v) > 1e-9) {
            c.push(v);
        }
    }
    match c.len() {
        4 => m.add_quad(q, normal),
        3 => m.add_polygon(&c, &[[0, 1, 2]], normal),
        _ => {}
    }
}

/// Normal of a vertical end face running from `a` to `b` in plan, facing `towards`.
fn end_normal(a: DVec3, b: DVec3, towards: DVec3) -> DVec3 {
    let e = b - a;
    let n = DVec3::new(-e.y, e.x, 0.0).normalize_or_zero();
    if n == DVec3::ZERO {
        towards
    } else if n.dot(towards) < 0.0 {
        -n
    } else {
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::walls::TopFace;
    use creabim_core::{ElementId, Gap, OpeningKind};
    use glam::DVec2;

    fn wall() -> Wall {
        Wall::new(
            ElementId::new(),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 6.0),
            0.2,
            3.0,
        )
    }

    fn opening(offset: f64, sill: f64, w: f64, h: f64) -> Opening {
        Opening {
            niche_depth: None,
            head: None,
            garage: None,
            host: ElementId::new(),
            kind: OpeningKind::Window,
            offset,
            sill,
            width: w,
            height: h,
            material: None,
            frame: Default::default(),
            flip_hand: false,
            flip_facing: false,
            no_outer_sill: false,
            no_inner_sill: false,
            threshold: false,
            threshold_material: None,
            penetration: None,
            setback: None,
            reveal: None,
            division: None,
            door: None,
            texts: None,
            performance: None,
        }
    }

    #[test]
    fn a_crossing_wall_leaves_a_gap() {
        let ends = WallEnds {
            gaps: vec![Gap {
                lo: [2.0, 2.0],
                hi: [2.3, 2.3],
                core: [0.0; 2],
                at: 0.0,
            }],
            ..Default::default()
        };
        let m = wall_mesh(&wall(), 0.0, &[], &ends, None);
        assert!(
            (m.volume() - 4.7 * 3.0 * 0.2).abs() < 1e-5,
            "{}",
            m.volume()
        );
    }

    #[test]
    fn an_attached_top_follows_the_slope() {
        // an underside over the whole wall, rising along it from 2.5 m at
        // its start to 3.5 m at its end
        let top = TopProfile {
            faces: vec![TopFace {
                outline: vec![
                    DVec2::new(0.0, 0.0),
                    DVec2::new(2.0, 0.0),
                    DVec2::new(2.0, 7.0),
                    DVec2::new(0.0, 7.0),
                ],
                g: DVec2::new(0.0, 0.2),
                c: 2.3,
            }],
            ..Default::default()
        };
        let m = wall_mesh(&wall(), 0.0, &[], &WallEnds::default(), Some(&top));
        assert!(
            (m.volume() - 5.0 * 3.0 * 0.2).abs() < 1e-5,
            "{}",
            m.volume()
        );
        let (_, hi) = m.bounds().unwrap();
        assert!((hi.z - 3.5).abs() < 1e-5);
        // where nothing is overhead it keeps its own height
        let mut away = top.clone();
        away.faces[0].outline = vec![
            DVec2::new(10.0, 0.0),
            DVec2::new(12.0, 0.0),
            DVec2::new(12.0, 2.0),
        ];
        let m = wall_mesh(&wall(), 0.0, &[], &WallEnds::default(), Some(&away));
        assert!((m.volume() - 5.0 * 3.0 * 0.2).abs() < 1e-5);
    }

    #[test]
    fn a_layer_run_on_by_hand_grows_by_its_run() {
        // the middle 100 mm of the wall, 20 mm past its end
        let band = (-0.05, 0.05);
        let m = wall_layer_mesh(
            &wall(),
            0.0,
            &[],
            &WallEnds::default(),
            None,
            band,
            true,
            [0.0, 0.02],
        );
        assert!(
            (m.volume() - 5.02 * 3.0 * 0.1).abs() < 1e-6,
            "{}",
            m.volume()
        );
        let (_, hi) = m.bounds().unwrap();
        assert!((hi.y - 6.02).abs() < 1e-9);
        // held back 50 mm at its start
        let m = wall_layer_mesh(
            &wall(),
            0.0,
            &[],
            &WallEnds::default(),
            None,
            band,
            false,
            [-0.05, 0.0],
        );
        assert!((m.volume() - 4.95 * 3.0 * 0.1).abs() < 1e-6);
    }

    #[test]
    fn plain_wall_is_a_closed_box() {
        let m = wall_mesh(&wall(), 0.0, &[], &WallEnds::default(), None);
        assert_eq!(m.triangle_count(), 12);
        assert!((m.volume() - 5.0 * 3.0 * 0.2).abs() < 1e-5);
    }

    #[test]
    fn openings_remove_their_volume() {
        let win = opening(1.0, 0.9, 1.2, 1.2);
        let door = opening(3.0, 0.0, 0.9, 2.1);
        let m = wall_mesh(&wall(), 3.0, &[&win, &door], &WallEnds::default(), None);
        let expected = (15.0 - 1.44 - 0.9 * 2.1) * 0.2;
        assert!((m.volume() - expected).abs() < 1e-4, "{}", m.volume());
        let (lo, hi) = m.bounds().unwrap();
        assert!((lo.z - 3.0).abs() < 1e-6 && (hi.z - 6.0).abs() < 1e-6);
    }

    #[test]
    fn a_shaped_head_leaves_a_closed_wall_less_its_own_area() {
        use creabim_core::headshape::{Head, HeadKind};
        let arc = Wall {
            bulge: 0.2,
            ..wall()
        };
        for w in [wall(), arc] {
            let plain = wall_mesh(&w, 0.0, &[], &WallEnds::default(), None).volume();
            for kind in HeadKind::ALL {
                for flip in [false, true] {
                    let mut o = opening(1.0, 0.9, 1.0, 1.2);
                    o.kind = OpeningKind::Window;
                    o.head = Some(Head {
                        flip,
                        ..Head::new(kind)
                    });
                    // a level one beside it, its edges across the arch
                    let beside = opening(2.5, 0.0, 0.8, 1.97);
                    let m = wall_mesh(&w, 0.0, &[&o, &beside], &WallEnds::default(), None);
                    assert!(m.is_closed(), "{kind:?}");
                    let gone = (o.area() + beside.area()) * w.thickness;
                    let off = (plain - m.volume() - gone).abs();
                    let near = if w.is_arc() { 0.03 * gone } else { 1e-4 };
                    assert!(off < near, "{kind:?} {flip}: {off}");
                }
            }
        }
    }

    #[test]
    fn a_niche_takes_only_its_depth_and_a_window_in_it_goes_through() {
        // the wall 0.2 thick: a niche 1.2 wide, 1.5 high, 0.08 deep
        let mut n = opening(1.0, 0.5, 1.2, 1.5);
        n.kind = OpeningKind::Niche;
        n.niche_depth = Some(0.08);
        let m = wall_mesh(&wall(), 0.0, &[&n], &WallEnds::default(), None);
        let whole = 15.0 * 0.2;
        assert!(
            (m.volume() - (whole - 1.2 * 1.5 * 0.08)).abs() < 1e-5,
            "{}",
            m.volume()
        );
        // a window in it cuts the rest of the wall there
        let win = opening(1.2, 0.9, 0.8, 0.9);
        let m = wall_mesh(&wall(), 0.0, &[&n, &win], &WallEnds::default(), None);
        let expected = whole - 1.2 * 1.5 * 0.08 - 0.8 * 0.9 * 0.12;
        assert!((m.volume() - expected).abs() < 1e-5, "{}", m.volume());
        // a layer the niche takes all of is cut as by a hole; one it
        // misses is whole
        let inner = wall_layer_mesh(
            &wall(),
            0.0,
            &[&n],
            &WallEnds::default(),
            None,
            (0.05, 0.1),
            false,
            [0.0; 2],
        );
        assert!((inner.volume() - (15.0 - 1.8) * 0.05).abs() < 1e-5);
        let outer = wall_layer_mesh(
            &wall(),
            0.0,
            &[&n],
            &WallEnds::default(),
            None,
            (-0.1, 0.0),
            false,
            [0.0; 2],
        );
        assert!((outer.volume() - 15.0 * 0.1).abs() < 1e-5);
    }

    #[test]
    fn opening_past_the_wall_end_is_clipped() {
        let o = opening(4.5, 1.0, 2.0, 1.0);
        let m = wall_mesh(&wall(), 0.0, &[&o], &WallEnds::default(), None);
        assert!((m.volume() - (15.0 - 0.5) * 0.2).abs() < 1e-4);
    }

    #[test]
    fn a_curved_wall_follows_its_arc_with_its_thickness_across_it() {
        // a half circle of radius 3 about the origin, 0.2 thick
        let mut w = Wall::new(
            ElementId::new(),
            DVec2::new(3.0, 0.0),
            DVec2::new(-3.0, 0.0),
            0.2,
            3.0,
        );
        w.bulge = -1.0;
        assert!((w.length() - std::f64::consts::PI * 3.0).abs() < 1e-9);
        let m = wall_mesh(&w, 0.0, &[], &WallEnds::default(), None);
        // every corner lies 2.9 or 3.1 from the centre: on its faces
        for p in &m.positions {
            let r = (p[0] as f64).hypot(p[1] as f64);
            assert!((r - 2.9).abs() < 1e-4 || (r - 3.1).abs() < 1e-4, "{r}");
        }
        // and it goes round through the far side
        assert!(m.positions.iter().any(|p| (p[1] as f64).abs() > 2.8));
        // a window in it sits on the arc too
        let win = opening(4.0, 0.9, 1.0, 1.2);
        let m = wall_mesh(&w, 0.0, &[&win], &WallEnds::default(), None);
        assert!(m.positions.iter().all(|p| {
            let r = (p[0] as f64).hypot(p[1] as f64);
            (r - 2.9).abs() < 1e-4 || (r - 3.1).abs() < 1e-4
        }));
    }
}
