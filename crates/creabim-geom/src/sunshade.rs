//! Sun shadows and surface colours in sections and elevations (George
//! 2026-12-04: "pohľady by mohli mať funkčné tieto nastavenia a mohli by
//! aj zobrazovať tiene"). What the view sees is rasterised once, each
//! seen point is tested against the sun's own depth image, and the
//! shadowed (and coloured) areas come back as clean vector fills drawn
//! under the linework: traced round, straightened, holes joined in.

use std::collections::HashMap;

use creabim_core::ElementId;
use glam::{DMat3, DVec2, DVec3};

use crate::plan::PlanItem;
use crate::scene::SceneItem;
use crate::section::{band_rows, cover_rows, extents, project_faces};

/// The sun of a section or elevation.
#[derive(Clone, Copy, Debug)]
pub struct SunLight {
    /// The direction sunlight travels, world axes (z down for a sun
    /// above the horizon), any length.
    pub ray: DVec3,
    /// 0 none to 1 black: the shadow the sun casts.
    pub opacity: f32,
}

impl SunLight {
    /// The sun of a view's shadow cue: shadows thrown `direction` (degrees
    /// from the drawing's x axis) `length` metres per metre of height.
    pub fn of(s: &creabim_core::styles::Shadows) -> Self {
        let a = s.direction.to_radians();
        Self {
            ray: DVec3::new(a.cos() * s.length, a.sin() * s.length, -1.0),
            opacity: s.opacity,
        }
    }
}

/// How the seen surfaces are filled, by the view's drawing style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SurfaceFill {
    /// White paper: only the shadows are filled.
    None,
    /// Each surface in its material's colour, lightened by `wash` (0 its
    /// own colour, 1 white).
    Material { wash: f32 },
    /// Every surface in one colour.
    Even([f32; 3]),
}

/// An own shadow (a face turned from the sun) draws this much as dark
/// as a cast one: the usual lighter tone of "vlastný tieň".
const OWN: f32 = 0.6;

/// The most cells along a side of the view's image.
const CELLS: f64 = 2048.0;

/// The smallest cell, m.
const SMALLEST: f64 = 0.005;

/// The fills of what `project` sees of `scene` (drawing x, y and depth,
/// `0..=depth` drawn, `crop` the stretch along the drawing): surfaces as
/// `fill` has them and, with `sun`, the shadows on them. Lowest first;
/// empty when there is nothing to fill.
pub fn surfaces<S: std::borrow::Borrow<SceneItem> + Sync>(
    scene: &[S],
    is_ground: &dyn Fn(ElementId) -> bool,
    project: &(dyn Fn(DVec3) -> DVec3 + Sync),
    depth: f64,
    crop: Option<(f64, f64)>,
    sun: Option<SunLight>,
    fill: SurfaceFill,
) -> Vec<PlanItem> {
    if sun.is_none() && fill == SurfaceFill::None {
        return vec![];
    }
    let faces = project_faces(scene, project, depth);
    let (lo, hi) = extents(&faces, crop);
    let size = hi - lo;
    let px = (size.x.max(size.y) / CELLS).max(SMALLEST);
    let w = (size.x / px).ceil() as usize + 1;
    let h = (size.y / px).ceil() as usize + 1;
    if w < 2 || h < 2 || w * h > 40_000_000 {
        return vec![];
    }
    // view → world: the projection is affine
    let o = project(DVec3::ZERO);
    let m = DMat3::from_cols(
        project(DVec3::X) - o,
        project(DVec3::Y) - o,
        project(DVec3::Z) - o,
    );
    if m.determinant().abs() < 1e-12 {
        return vec![];
    }
    let inv = m.inverse();
    let world = |p: DVec3| inv * (p - o);
    // the way the viewer looks, in world axes
    let look = (inv * DVec3::Z).normalize_or_zero();
    // every triangle in cells, with its face's normal toward the viewer
    // and its element's colour
    let mut tris: Vec<[DVec3; 3]> = vec![];
    let mut normals: Vec<DVec3> = vec![];
    let mut colours: Vec<u32> = vec![];
    let mut palette: Vec<[f32; 3]> = vec![];
    let mut keys: HashMap<[u32; 3], u32> = HashMap::new();
    let mut world_tris: Vec<[DVec3; 3]> = vec![];
    let mut ground: Vec<bool> = vec![];
    for (k, (_, _, ts)) in faces.iter().enumerate() {
        let item: &SceneItem = scene[k].borrow();
        let g = is_ground(item.id);
        let c = item.color;
        let key = c.map(f32::to_bits);
        let ci = *keys.entry(key).or_insert_with(|| {
            palette.push(c);
            palette.len() as u32 - 1
        });
        for t in ts {
            let wt = t.map(world);
            let mut n = (wt[1] - wt[0]).cross(wt[2] - wt[0]).normalize_or_zero();
            if n.dot(look) > 0.0 {
                n = -n;
            }
            tris.push(t.map(|p| DVec3::new((p.x - lo.x) / px, (p.y - lo.y) / px, p.z)));
            normals.push(n);
            colours.push(ci);
            world_tris.push(wt);
            ground.push(g);
        }
    }
    // the nearest triangle in each cell
    let cells = raster(&tris, w, h);
    // what each cell shows: its colour and how the sun falls on it
    // (0 lit, 1 turned away, 2 in a cast shadow)
    let mut state = vec![0u8; w * h];
    if let Some(sun) = sun {
        let ray = sun.ray.normalize_or_zero();
        if ray.z < -1e-6 {
            shade(
                &cells,
                &normals,
                &world_tris,
                &ground,
                w,
                lo,
                px,
                &world,
                ray,
                &mut state,
            );
        }
    }
    let mut out = vec![];
    let darken = |c: [f32; 3], k: f32| c.map(|v| v * (1.0 - k));
    let (cast, own) = match sun {
        Some(s) => {
            let k = s.opacity.clamp(0.0, 1.0);
            (k, k * OWN)
        }
        None => (0.0, 0.0),
    };
    let to_drawing = |p: DVec2| lo + p * px;
    let mut push = |rings: Vec<Vec<DVec2>>, rgb: [f32; 3]| {
        for points in rings {
            out.push(PlanItem::Shade {
                id: ElementId::NIL,
                points: points.into_iter().map(to_drawing).collect(),
                rgb,
            });
        }
    };
    // the box of cells each colour (and the shadows) take up
    let grow = |b: &mut (usize, usize, usize, usize), i: usize| {
        let (x, y) = (i % w, i / w);
        *b = (b.0.min(x), b.1.min(y), b.2.max(x + 1), b.3.max(y + 1));
    };
    let none = (usize::MAX, usize::MAX, 0, 0);
    let mut shadow_box = none;
    let mut boxes = vec![none; palette.len()];
    for i in 0..w * h {
        if cells[i] == EMPTY {
            continue;
        }
        if state[i] >= 1 {
            grow(&mut shadow_box, i);
        }
        grow(&mut boxes[colours[cells[i] as usize] as usize], i);
    }
    match fill {
        SurfaceFill::None => {
            let paper = [1.0; 3];
            if own > 0.0 {
                push(
                    regions_in(w, h, shadow_box, SPECK, |i| state[i] >= 1),
                    darken(paper, own),
                );
            }
            if cast > 0.0 {
                push(
                    regions_in(w, h, shadow_box, SPECK, |i| state[i] == 2),
                    darken(paper, cast),
                );
            }
        }
        _ => {
            // each colour whole, then its shadows over it: nested, so no
            // gap opens between a surface and its shadow
            let groups: Vec<(Option<u32>, [f32; 3], Window)> = match fill {
                SurfaceFill::Even(c) => vec![(None, c, (0, 0, w, h))],
                SurfaceFill::Material { wash } => palette
                    .iter()
                    .enumerate()
                    .map(|(k, c)| (Some(k as u32), c.map(|v| v + (1.0 - v) * wash), boxes[k]))
                    .collect(),
                SurfaceFill::None => vec![],
            };
            for (g, rgb, window) in groups {
                let mine = |i: usize| {
                    let t = cells[i];
                    t != EMPTY && g.is_none_or(|g| colours[t as usize] == g)
                };
                // every bit of a surface kept: a speck left out would be a
                // white hole in the colours
                let whole = regions_in(w, h, window, 0.5, mine);
                if whole.is_empty() {
                    continue;
                }
                push(whole, rgb);
                if own > 0.0 {
                    push(
                        regions_in(w, h, window, SPECK, |i| mine(i) && state[i] >= 1),
                        darken(rgb, own),
                    );
                }
                if cast > 0.0 {
                    push(
                        regions_in(w, h, window, SPECK, |i| mine(i) && state[i] == 2),
                        darken(rgb, cast),
                    );
                }
            }
        }
    }
    out
}

/// No triangle in the cell.
pub(crate) const EMPTY: u32 = u32::MAX;

/// Cells x from, y from, x to, y to (the ends left out).
type Window = (usize, usize, usize, usize);

/// A cell seen lit-facing or not: its index, its point in the world and
/// where the sun sees that, and how slanting the sun falls on it (none
/// for a face turned from the sun).
type Seen = (usize, DVec3, DVec3, Option<f64>);

/// How much nearer a face must be to hide one drawn first, m.
const FLUSH: f32 = 0.002;

/// The index of the nearest of `tris` (cells, depth in z) in each cell of
/// a `w` × `h` grid, on every core.
pub(crate) fn raster(tris: &[[DVec3; 3]], w: usize, h: usize) -> Vec<u32> {
    let mut nearest = vec![EMPTY; w * h];
    let mut depth = vec![f32::INFINITY; w * h];
    let rows = band_rows(h);
    std::thread::scope(|scope| {
        for (k, (nc, dc)) in nearest
            .chunks_mut(rows * w)
            .zip(depth.chunks_mut(rows * w))
            .enumerate()
        {
            scope.spawn(move || {
                let y0 = k * rows;
                let base = y0 * w;
                for (i, t) in tris.iter().enumerate() {
                    cover_rows(t, w, h, y0..(y0 + rows).min(h), |c, d| {
                        let j = c - base;
                        // two faces flush (the ground and a pit's slope in
                        // one plane): the first keeps the cell, so the
                        // colours don't flicker between them
                        if d < dc[j] - FLUSH {
                            dc[j] = d;
                            nc[j] = i as u32;
                        }
                    });
                }
            });
        }
    });
    nearest
}

/// Mark in `state` the cells turned away from the sun (1) and those in a
/// shadow cast on them (2). `ray` is the unit direction sunlight travels.
/// The `ground`'s triangles cast no shadow, and what lies under the
/// ground (the footings an elevation shows) gets none.
#[allow(clippy::too_many_arguments)]
fn shade(
    cells: &[u32],
    normals: &[DVec3],
    world_tris: &[[DVec3; 3]],
    ground: &[bool],
    w: usize,
    lo: DVec2,
    px: f64,
    world: &dyn Fn(DVec3) -> DVec3,
    ray: DVec3,
    state: &mut [u8],
) {
    let to_sun = -ray;
    // the sun's axes: across its rays (u, v) and along them (depth)
    let u = if ray.cross(DVec3::Z).length_squared() > 1e-9 {
        ray.cross(DVec3::Z).normalize()
    } else {
        DVec3::X
    };
    let v = ray.cross(u).normalize();
    let sun = |p: DVec3| DVec3::new(p.dot(u), p.dot(v), p.dot(ray));
    // each cell's point where the sun sees it, how slanting the sun falls
    // on it, none for a face turned away; on every core
    let dir = world(DVec3::Z) - world(DVec3::ZERO);
    let base = world(lo.extend(0.0));
    let (ex, ey) = (
        world(DVec3::new(lo.x + px, lo.y, 0.0)) - base,
        world(DVec3::new(lo.x, lo.y + px, 0.0)) - base,
    );
    let cores = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 16);
    let chunk = cells.len().div_ceil(cores * 4).max(1);
    let pieces: Vec<Vec<Seen>> = std::thread::scope(|scope| {
        let handles: Vec<_> = cells
            .chunks(chunk)
            .enumerate()
            .map(|(k, part)| {
                scope.spawn(move || {
                    let mut out = vec![];
                    for (j, &t) in part.iter().enumerate() {
                        if t == EMPTY {
                            continue;
                        }
                        let i = k * chunk + j;
                        let c = normals[t as usize].dot(to_sun);
                        // the cell's centre on its triangle: the triangle's
                        // plane met by the line of sight through the centre
                        let (x, y) = ((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                        let tri = &world_tris[t as usize];
                        let p0 = base + ex * x + ey * y;
                        let nn = (tri[1] - tri[0]).cross(tri[2] - tri[0]);
                        let den = nn.dot(dir);
                        if den.abs() < 1e-12 {
                            continue;
                        }
                        let p = p0 + dir * (nn.dot(tri[0] - p0) / den);
                        let tan =
                            (c > 0.02).then(|| (((1.0 - c * c).max(0.0)).sqrt() / c).min(8.0));
                        out.push((i, p, sun(p), tan));
                    }
                    out
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("a shadow worker panicked"))
            .collect()
    });
    let points: Vec<Seen> = pieces.into_iter().flatten().collect();
    if points.is_empty() {
        return;
    }
    // the sun's depth images over those points: of what casts shadows
    // and of the ground
    let (mut slo, mut shi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
    for (_, _, q, _) in &points {
        slo = slo.min(q.truncate());
        shi = shi.max(q.truncate());
    }
    // a little coarser than the view: its edges straightened anyway
    let spx = (1.5 * px).max((shi - slo).max_element() / 3000.0);
    slo -= DVec2::splat(2.0 * spx);
    shi += DVec2::splat(2.0 * spx);
    let sw = ((shi.x - slo.x) / spx).ceil() as usize + 1;
    let sh = ((shi.y - slo.y) / spx).ceil() as usize + 1;
    let stris: Vec<([DVec3; 3], bool)> = world_tris
        .iter()
        .zip(ground)
        .map(|(t, g)| {
            (
                t.map(|p| {
                    let q = sun(p);
                    DVec3::new((q.x - slo.x) / spx, (q.y - slo.y) / spx, q.z)
                }),
                *g,
            )
        })
        .collect();
    let mut sdepth = vec![f32::INFINITY; sw * sh];
    let mut snear = vec![EMPTY; sw * sh];
    let mut gdepth = vec![f32::INFINITY; sw * sh];
    let rows = band_rows(sh);
    std::thread::scope(|scope| {
        for (k, ((dc, nc), gc)) in sdepth
            .chunks_mut(rows * sw)
            .zip(snear.chunks_mut(rows * sw))
            .zip(gdepth.chunks_mut(rows * sw))
            .enumerate()
        {
            let stris = &stris;
            scope.spawn(move || {
                let y0 = k * rows;
                let base = y0 * sw;
                for (ti, (t, g)) in stris.iter().enumerate() {
                    if *g {
                        cover_rows(t, sw, sh, y0..(y0 + rows).min(sh), |c, d| {
                            if d < gc[c - base] {
                                gc[c - base] = d;
                            }
                        });
                    } else {
                        cover_rows(t, sw, sh, y0..(y0 + rows).min(sh), |c, d| {
                            if d < dc[c - base] {
                                dc[c - base] = d;
                                nc[c - base] = ti as u32;
                            }
                        });
                    }
                }
            });
        }
    });
    let cell_of = |q: DVec3| -> Option<(usize, usize)> {
        let x = ((q.x - slo.x) / spx).floor();
        let y = ((q.y - slo.y) / spx).floor();
        (x >= 0.0 && y >= 0.0 && (x as usize) < sw && (y as usize) < sh)
            .then_some((x as usize, y as usize))
    };
    // lit points kept, to look at again by the edges of the shadows
    let mut lit_at: Vec<Option<(DVec3, DVec3)>> = vec![None; state.len()];
    for (i, p, q, tan) in points {
        let Some((x, y)) = cell_of(q) else {
            continue;
        };
        let k = y * sw + x;
        // under the ground: no sun, and no shadow drawn either
        if q.z > gdepth[k] as f64 + 0.01 + 3.0 * spx {
            continue;
        }
        let Some(tan) = tan else {
            state[i] = 1;
            continue;
        };
        let bias = 0.01 + spx * (1.0 + 1.5 * tan);
        if q.z > sdepth[k] as f64 + bias {
            state[i] = 2;
        }
        lit_at[i] = Some((p, q));
    }
    // the edges of the cast shadows worked out exactly: each cell there
    // (lit or not, beside one that is the other) by its ray to the sun
    // against the triangles the sun sees around it, so a shadow's edge
    // follows what casts it and not the sun's coarser image
    let h = state.len() / w;
    let edge: Vec<usize> = (0..state.len())
        .filter(|&i| lit_at[i].is_some())
        .filter(|&i| {
            let (x, y) = (i % w, i / w);
            let me = state[i] == 2;
            (x.saturating_sub(1)..=(x + 1).min(w - 1)).any(|xx| {
                (y.saturating_sub(1)..=(y + 1).min(h - 1)).any(|yy| {
                    let j = yy * w + xx;
                    j != i && lit_at[j].is_some() && (state[j] == 2) != me
                })
            })
        })
        .collect();
    const AROUND: isize = 2;
    let decide = |i: usize| -> (usize, bool) {
        let Some((p, q)) = lit_at[i] else {
            return (i, state[i] == 2);
        };
        let Some((x, y)) = cell_of(q) else {
            return (i, state[i] == 2);
        };
        let mut seen: Vec<u32> = vec![];
        for yy in y as isize - AROUND..=y as isize + AROUND {
            for xx in x as isize - AROUND..=x as isize + AROUND {
                if xx < 0 || yy < 0 || xx as usize >= sw || yy as usize >= sh {
                    continue;
                }
                let t = snear[yy as usize * sw + xx as usize];
                if t != EMPTY && !seen.contains(&t) {
                    seen.push(t);
                }
            }
        }
        let hit = seen
            .iter()
            .any(|&t| ray_hits(p, to_sun, &world_tris[t as usize], 0.004));
        (i, hit)
    };
    let decided: Vec<(usize, bool)> = std::thread::scope(|scope| {
        let decide = &decide;
        let part = edge.len().div_ceil(cores * 4).max(1);
        let handles: Vec<_> = edge
            .chunks(part)
            .map(|c| scope.spawn(move || c.iter().map(|&i| decide(i)).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a shadow worker panicked"))
            .collect()
    });
    for (i, shadowed) in decided {
        state[i] = if shadowed { 2 } else { 0 };
    }
}

/// Does the ray from `o` along `d` (unit) meet triangle `t` further
/// than `near` along it (Möller-Trumbore)?
fn ray_hits(o: DVec3, d: DVec3, t: &[DVec3; 3], near: f64) -> bool {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let pv = d.cross(e2);
    let det = e1.dot(pv);
    if det.abs() < 1e-12 {
        return false;
    }
    let inv = 1.0 / det;
    let tv = o - t[0];
    let u = tv.dot(pv) * inv;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return false;
    }
    let qv = tv.cross(e1);
    let v = d.dot(qv) * inv;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return false;
    }
    e2.dot(qv) * inv > near
}

/// The areas of the cells of a `w` × `h` grid where `inside` holds, as
/// outlines in cells (cell x, y from x, y to x + 1, y + 1), each with its holes
/// joined in: traced round between the cells, straightened to within
/// [`STRAIGHT`] of a cell, specks of under [`SPECK`] cells left out.
#[cfg(test)]
pub(crate) fn regions(w: usize, h: usize, inside: impl Fn(usize) -> bool) -> Vec<Vec<DVec2>> {
    regions_in(w, h, (0, 0, w, h), SPECK, inside)
}

/// [`regions`] of the cells within `window` (x from, y from, x to, y to,
/// the ends left out) only, nothing outside it inside, areas under
/// `speck` cells² left out.
fn regions_in(
    w: usize,
    h: usize,
    window: Window,
    speck: f64,
    inside: impl Fn(usize) -> bool,
) -> Vec<Vec<DVec2>> {
    if window.0 >= window.2.min(w) || window.1 >= window.3.min(h) {
        return vec![];
    }
    let (wx0, wy0, wx1, wy1) = (
        window.0 as isize,
        window.1 as isize,
        window.2.min(w) as isize,
        window.3.min(h) as isize,
    );
    if wx0 >= wx1 || wy0 >= wy1 {
        return vec![];
    }
    let at = |x: isize, y: isize| -> bool {
        x >= wx0 && y >= wy0 && x < wx1 && y < wy1 && inside(y as usize * w + x as usize)
    };
    // the sides of the inside cells that face an outside one, each with
    // the inside on its left, between the cells' corners (a cell x, y
    // spans x..x + 1, y..y + 1)
    let mut out_of: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    let mut any = false;
    for y in wy0..wy1 {
        for x in wx0..wx1 {
            if !at(x, y) {
                continue;
            }
            any = true;
            let (x, y) = (x as i32, y as i32);
            let mut side = |p: (i32, i32), q: (i32, i32)| out_of.entry(p).or_default().push(q);
            if !at(x as isize, y as isize - 1) {
                side((x, y), (x + 1, y));
            }
            if !at(x as isize + 1, y as isize) {
                side((x + 1, y), (x + 1, y + 1));
            }
            if !at(x as isize, y as isize + 1) {
                side((x + 1, y + 1), (x, y + 1));
            }
            if !at(x as isize - 1, y as isize) {
                side((x, y + 1), (x, y));
            }
        }
    }
    if !any {
        return vec![];
    }
    // the sides chained into loops; where two cells touch only at a
    // corner, the loop turns left there (each cell's area its own)
    let mut loops: Vec<Vec<DVec2>> = vec![];
    let mut starts: Vec<(i32, i32)> = out_of.keys().copied().collect();
    starts.sort_unstable();
    for s in starts {
        while let Some(first) = out_of.get_mut(&s).and_then(|v| v.pop()) {
            let mut ring = vec![s];
            let (mut from, mut p) = (s, first);
            while p != s {
                ring.push(p);
                let Some(nexts) = out_of.get_mut(&p) else {
                    break;
                };
                if nexts.is_empty() {
                    break;
                }
                let d_in = (p.0 - from.0, p.1 - from.1);
                // the leftmost turn: the greatest cross product
                let k = (0..nexts.len())
                    .max_by_key(|&k| {
                        let q = nexts[k];
                        let d = (q.0 - p.0, q.1 - p.1);
                        d_in.0 * d.1 - d_in.1 * d.0
                    })
                    .unwrap_or(0);
                let q = nexts.swap_remove(k);
                from = p;
                p = q;
            }
            if ring.len() >= 4 {
                let pts: Vec<DVec2> = corners_only(&ring)
                    .into_iter()
                    .map(|(x, y)| DVec2::new(x as f64, y as f64))
                    .collect();
                loops.push(straighten(&pts, STRAIGHT));
            }
        }
    }
    // outlines (anticlockwise) and holes (clockwise), the specks left out
    let mut outers: Vec<(Vec<DVec2>, f64, Vec<Vec<DVec2>>)> = vec![];
    let mut holes: Vec<Vec<DVec2>> = vec![];
    for l in loops {
        let a = area(&l);
        if a.abs() < speck || l.len() < 3 {
            continue;
        }
        if a > 0.0 {
            outers.push((l, a, vec![]));
        } else {
            holes.push(l);
        }
    }
    outers.sort_by(|a, b| a.1.total_cmp(&b.1));
    for hole in holes {
        // the smallest outline round it
        let p = hole[0];
        if let Some(o) = outers.iter_mut().find(|o| contains(&o.0, p)) {
            o.2.push(hole);
        }
    }
    outers
        .into_iter()
        .map(|(o, _, hs)| if hs.is_empty() { o } else { join_holes(o, hs) })
        .collect()
}

/// How far a traced outline may be straightened, cells: a staircase
/// of cells along a slanting edge comes out as one straight line.
const STRAIGHT: f64 = 0.9;

/// A loop of cell corners with the points along straight runs left out.
fn corners_only(ring: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let n = ring.len();
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) != 0
        })
        .map(|i| ring[i])
        .collect()
}

/// The smallest area kept, cells².
const SPECK: f64 = 6.0;

fn area(p: &[DVec2]) -> f64 {
    (0..p.len())
        .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
        .sum::<f64>()
        / 2.0
}

fn contains(poly: &[DVec2], p: DVec2) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A closed outline with its points closer than `tol` to the straight
/// line through their neighbours kept left out (Douglas-Peucker, from
/// its two points furthest apart).
fn straighten(ring: &[DVec2], tol: f64) -> Vec<DVec2> {
    let n = ring.len();
    if n < 4 {
        return ring.to_vec();
    }
    // two anchors far apart: the first point and the one furthest from it
    let far = (1..n)
        .max_by(|&i, &j| {
            ring[i]
                .distance_squared(ring[0])
                .total_cmp(&ring[j].distance_squared(ring[0]))
        })
        .unwrap_or(n / 2);
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[far] = true;
    let idx = |i: usize| ring[i % n];
    let mut stack = vec![(0usize, far), (far, n)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (p, q) = (idx(a), idx(b));
        let d = q - p;
        let len = d.length();
        let mut best = (0.0, a);
        for i in a + 1..b {
            let r = idx(i) - p;
            let dist = if len < 1e-12 {
                r.length()
            } else {
                (d.perp_dot(r) / len).abs()
            };
            if dist > best.0 {
                best = (dist, i);
            }
        }
        if best.0 > tol {
            keep[best.1 % n] = true;
            stack.push((a, best.1));
            stack.push((best.1, b));
        }
    }
    ring.iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

/// An outline (anticlockwise) with its holes (clockwise) inside it,
/// joined in by bridges that cross nothing, as one outline to fill: each
/// hole, rightmost first, from its rightmost point straight right to the
/// outline's nearest edge and to the point of that edge it can see.
fn join_holes(outer: Vec<DVec2>, mut holes: Vec<Vec<DVec2>>) -> Vec<DVec2> {
    let rightmost = |h: &[DVec2]| {
        (0..h.len())
            .max_by(|&i, &j| h[i].x.total_cmp(&h[j].x).then(h[j].y.total_cmp(&h[i].y)))
            .unwrap_or(0)
    };
    holes.sort_by(|a, b| {
        let (ra, rb) = (a[rightmost(a)].x, b[rightmost(b)].x);
        rb.total_cmp(&ra)
    });
    let mut out = outer;
    for hole in holes {
        let m = rightmost(&hole);
        let mp = hole[m];
        // the nearest edge of the outline straight right of mp
        let n = out.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..n {
            let (a, b) = (out[i], out[(i + 1) % n]);
            if (a.y - b.y).abs() < 1e-12 || mp.y < a.y.min(b.y) || mp.y > a.y.max(b.y) {
                continue;
            }
            let t = (mp.y - a.y) / (b.y - a.y);
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let x = a.x + (b.x - a.x) * t;
            if x >= mp.x - 1e-9 && best.is_none_or(|(bx, _)| x < bx) {
                best = Some((x, i));
            }
        }
        let Some((x, i)) = best else {
            continue;
        };
        // the end of that edge further right, unless another point of the
        // outline lies in the triangle it makes with the ray: then the one
        // of those nearest the ray's direction
        let (a, b) = (out[i], out[(i + 1) % n]);
        let mut pick = if a.x > b.x { i } else { (i + 1) % n };
        let hit = DVec2::new(x, mp.y);
        let tri = [mp, hit, out[pick]];
        let mut best_angle = f64::MAX;
        for (j, p) in out.iter().enumerate() {
            if j == pick || p.x < mp.x {
                continue;
            }
            if in_triangle(*p, tri) {
                let d = *p - mp;
                let angle = d.y.abs().atan2(d.x);
                if angle < best_angle - 1e-12 {
                    best_angle = angle;
                    pick = j;
                }
            }
        }
        // out[..=pick], the hole from mp round to mp, back to out[pick]
        let mut next = out[..=pick].to_vec();
        next.extend(hole[m..].iter().copied());
        next.extend(hole[..=m].iter().copied());
        next.extend(out[pick..].iter().copied());
        out = next;
    }
    out
}

fn in_triangle(p: DVec2, t: [DVec2; 3]) -> bool {
    let s = |a: DVec2, b: DVec2| (b - a).perp_dot(p - a);
    let (d1, d2, d3) = (s(t[0], t[1]), s(t[1], t[2]), s(t[2], t[0]));
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_of_cells_traces_round_as_four_corners() {
        let (w, h) = (10, 10);
        let rings = regions(w, h, |i| {
            let (x, y) = (i % w, i / w);
            (2..7).contains(&x) && (3..8).contains(&y)
        });
        assert_eq!(rings.len(), 1);
        let a = area(&rings[0]);
        // 5 × 5 cells, square
        assert!((a - 25.0).abs() < 1e-9, "{a} {:?}", rings[0]);
        assert_eq!(rings[0].len(), 4, "{:?}", rings[0]);
    }

    #[test]
    fn a_hole_is_joined_into_its_outline() {
        let (w, h) = (20, 20);
        let rings = regions(w, h, |i| {
            let (x, y) = (i % w, i / w);
            let outer = (2..18).contains(&x) && (2..18).contains(&y);
            let hole = (7..12).contains(&x) && (7..12).contains(&y);
            outer && !hole
        });
        assert_eq!(rings.len(), 1);
        let a = area(&rings[0]);
        assert!((a - (16.0 * 16.0 - 5.0 * 5.0)).abs() < 1e-9, "{a}");
        // it fills as the ring it is
        let tris = creabim_core::polygon::triangulate(&rings[0]);
        let filled: f64 = tris
            .iter()
            .map(|t| {
                let (a, b, c) = (rings[0][t[0]], rings[0][t[1]], rings[0][t[2]]);
                ((b - a).perp_dot(c - a) / 2.0).abs()
            })
            .sum();
        assert!((filled - a).abs() < 1.0, "{filled} vs {a}");
    }

    #[test]
    fn a_diagonal_edge_comes_out_straight() {
        let (w, h) = (60, 60);
        let rings = regions(w, h, |i| {
            let (x, y) = (i % w, i / w);
            x > 5 && y > 5 && x < 55 && y < 55 && y > x
        });
        assert_eq!(rings.len(), 1);
        assert!(rings[0].len() <= 8, "{} points", rings[0].len());
    }
}

#[cfg(test)]
mod hood_holes {
    use super::*;
    use creabim_core::polygon::signed_area2;
    /// A roof's colour round a hood standing on it, its shadow beside it:
    /// filled whole wherever the hood stands (George 2026-12-05: a wedge
    /// of the roof went missing; ear clipping had stopped short in about
    /// one place in ten).
    #[test]
    fn a_roof_round_a_hood_fills_whole_wherever_it_stands() {
        let (w, h) = (400usize, 160usize);
        let mut seed: u64 = 12345;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % 10000) as f64 / 10000.0
        };
        let mut bad = 0;
        for _ in 0..600 {
            // a hipped roof face seen: a trapezoid, eaves at y 140, ridge at 20
            let (bx, by) = (20.0 + rnd() * 360.0, 25.0 + rnd() * 110.0);
            let (bw, bh) = (2.0 + rnd() * 12.0, 3.0 + rnd() * 25.0);
            let sx = rnd() * 15.0;
            let tilt = rnd() * 0.3;
            let inside = |i: usize| {
                let (x, y) = ((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                let roof = y > 20.0
                    && y < 140.0
                    && x > 10.0 + (140.0 - y) * 1.2
                    && x < 390.0 - (140.0 - y) * 1.2;
                let blob =
                    (x - bx).abs() < bw && y > by - bh && y < by + bw * 0.3 + (x - bx) * tilt;
                let shadow = x > bx && x < bx + bw + sx && (y - by).abs() < bw * 0.4;
                roof && !(blob && !shadow)
            };
            for ring in regions(w, h, inside) {
                let want = signed_area2(&ring).abs() / 2.0;
                let got: f64 = creabim_core::polygon::fill_triangles(&ring)
                    .iter()
                    .map(|t| signed_area2(t).abs() / 2.0)
                    .sum();
                if (want - got).abs() > want * 0.01 {
                    bad += 1;
                }
            }
        }
        assert_eq!(bad, 0);
    }
}
