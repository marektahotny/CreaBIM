//! A mass shaped as a building in a few numbers (George 2026-12-29: "velmi
//! rychlo v 3D vymodelovat hmotu napriklad susedneho domu aj so strechou"):
//! an outline, the walls' height and a roof over it. The form makes the
//! mass's mesh ([`MassForm::mesh`]); it is kept beside the mesh
//! ([`crate::FreeMesh::form`]) and drives it as long as nobody edited the
//! mesh by hand. Once a corner or a face is moved freely the mesh is what
//! counts and the numbers wait, to be taken up again.

use crate::members::{self, clip_half_plane, is_convex, offset_edges, Roof, RoofFace, RoofShape};
use crate::members::{Grip, GripMove, RoofSlope};
use crate::{polygon, EditMesh, ElementId, FreeMesh, Model};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

/// The roof over a mass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MassRoof {
    #[default]
    Flat,
    /// One slope (pultová).
    Shed,
    /// Two slopes and upright ends (sedlová).
    Gable,
    /// A slope from every side (valbová).
    Hip,
    /// Gable ends with a hip over their upper part (polvalbová).
    HalfHip,
    /// Every side up to one point (stanová).
    Pyramid,
    /// Two pitches, the lower one steeper (manzardová).
    Mansard,
    /// A round vault (oblúková).
    Arch,
}

impl MassRoof {
    pub const ALL: [MassRoof; 8] = [
        MassRoof::Flat,
        MassRoof::Shed,
        MassRoof::Gable,
        MassRoof::Hip,
        MassRoof::HalfHip,
        MassRoof::Pyramid,
        MassRoof::Mansard,
        MassRoof::Arch,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MassRoof::Flat => "Flat roof",
            MassRoof::Shed => "Mono-pitch roof",
            MassRoof::Gable => "Gable roof",
            MassRoof::Hip => "Hip roof",
            MassRoof::HalfHip => "Half-hip roof",
            MassRoof::Pyramid => "Pyramid roof",
            MassRoof::Mansard => "Mansard roof",
            MassRoof::Arch => "Arched roof",
        }
    }

    /// The slope a new one starts at, degrees: only a start to be set.
    pub fn start_pitch(self) -> f64 {
        match self {
            MassRoof::Shed => 10.0,
            MassRoof::Mansard => 65.0,
            MassRoof::Arch => 60.0,
            _ => 35.0,
        }
    }

    /// Its slope runs from a side that can be chosen.
    pub fn turns(self) -> bool {
        matches!(
            self,
            MassRoof::Shed
                | MassRoof::Gable
                | MassRoof::HalfHip
                | MassRoof::Mansard
                | MassRoof::Arch
        )
    }
}

/// A building's mass: see the module.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MassForm {
    /// Its outline about the mass's origin, counter-clockwise.
    pub outline: Vec<DVec2>,
    /// The walls' height, to where the roof's surface meets them.
    pub wall: f64,
    #[serde(default)]
    pub roof: MassRoof,
    /// The slope, degrees: a mansard's lower one, a vault's at its
    /// springing (90 is a half circle).
    #[serde(default)]
    pub pitch: f64,
    /// A mono-pitch roof's low side; the side the ridge runs along.
    #[serde(default)]
    pub edge: usize,
    /// How much of a half-hipped gable is upright, 0 to 1.
    #[serde(default = "half")]
    pub upright: f64,
    /// A mansard's upper slope, degrees, and how high the lower one goes.
    #[serde(default = "upper")]
    pub upper: f64,
    #[serde(default = "lower_height")]
    pub lower_height: f64,
    /// How far the roof runs past the walls; naught for a plain body.
    #[serde(default)]
    pub overhang: f64,
}

fn half() -> f64 {
    0.5
}
fn upper() -> f64 {
    25.0
}
fn lower_height() -> f64 {
    2.0
}

/// How thick an overhanging roof is, measured upright.
const ROOF_THICKNESS: f64 = 0.2;
/// Two points nearer than this are one.
const SAME: f64 = 1e-4;
/// An outline of more corners (a circle's) shows no grips on them.
const MOST_GRIPS: usize = 24;

impl Default for MassForm {
    fn default() -> Self {
        Self {
            outline: polygon::rectangle(DVec2::new(-5.0, -4.0), DVec2::new(5.0, 4.0)),
            wall: 3.0,
            roof: MassRoof::Gable,
            pitch: MassRoof::Gable.start_pitch(),
            edge: 0,
            upright: half(),
            upper: upper(),
            lower_height: lower_height(),
            overhang: 0.0,
        }
    }
}

impl MassForm {
    /// This form over `outline` in plan, laid along its longest side: the
    /// mass, standing `base` over `level`.
    pub fn mass(&self, level: Option<ElementId>, outline: &[DVec2], base: f64) -> Option<FreeMesh> {
        let mut pts: Vec<DVec2> = vec![];
        for p in outline {
            if pts.last().is_none_or(|q| q.distance(*p) > SAME) {
                pts.push(*p);
            }
        }
        while pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) <= SAME {
            pts.pop();
        }
        if pts.len() < 3 || polygon::self_intersects(&pts, true) {
            return None;
        }
        if polygon::signed_area2(&pts) < 0.0 {
            pts.reverse();
        }
        let n = pts.len();
        let long = (0..n).max_by(|&a, &b| {
            let len = |i: usize| (pts[i].distance(pts[(i + 1) % n]) * 1e6).round();
            // of equal ones the first
            len(a).total_cmp(&len(b)).then(b.cmp(&a))
        })?;
        let x = (pts[(long + 1) % n] - pts[long]).try_normalize()?;
        let own = |p: DVec2| DVec2::new(p.dot(x), -p.perp_dot(x));
        let local: Vec<DVec2> = pts.iter().map(|p| own(*p)).collect();
        let (lo, hi) = bounds(&local);
        let mid = (lo + hi) / 2.0;
        let form = MassForm {
            outline: local.iter().map(|p| *p - mid).collect(),
            edge: long,
            ..self.clone()
        };
        let mesh = form.mesh();
        mesh.validate().ok()?;
        let at = x * mid.x + x.perp() * mid.y;
        let mut m = FreeMesh::new(level, at.extend(base), mesh);
        m.rotation = x.to_angle().to_degrees().rem_euclid(360.0);
        m.form = Some(Box::new(form));
        Some(m)
    }

    /// Its size when the outline is a rectangle along its own axes:
    /// length and width.
    pub fn rectangle(&self) -> Option<DVec2> {
        let o = &self.outline;
        if o.len() != 4 {
            return None;
        }
        let square = (0..4).all(|i| {
            let d = o[(i + 1) % 4] - o[i];
            d.x.abs() < SAME || d.y.abs() < SAME
        });
        let (lo, hi) = bounds(o);
        square.then_some(hi - lo)
    }

    /// Makes a rectangle's length and width these, about its middle.
    pub fn set_rectangle(&mut self, size: DVec2) {
        let Some(was) = self.rectangle() else { return };
        let k = size.max(DVec2::splat(0.1)) / was;
        let (lo, hi) = bounds(&self.outline);
        let mid = (lo + hi) / 2.0;
        for p in &mut self.outline {
            *p = mid + (*p - mid) * k;
        }
    }

    /// The next side for the ridge to run along, or the slope to rise
    /// from.
    pub fn turn_roof(&mut self) {
        self.edge = (self.edge + 1) % self.outline.len().max(1);
    }

    /// The sides that stay upright under a roof with gable ends.
    fn ends(&self) -> Vec<bool> {
        let o = &self.outline;
        let n = o.len();
        let dir = |i: usize| (o[(i + 1) % n] - o[i]).normalize_or_zero();
        if is_convex(o) {
            let ridge = dir(self.edge % n);
            let cos = 20f64.to_radians().cos();
            return (0..n).map(|i| dir(i).dot(ridge).abs() <= cos).collect();
        }
        // wings: the short side at the tip of each
        let len = |i: usize| o[(i + 1) % n].distance(o[i]);
        let convex = |i: usize| dir((i + n - 1) % n).perp_dot(dir(i)) > 1e-9;
        (0..n)
            .map(|i| {
                let (before, after) = ((i + n - 1) % n, (i + 1) % n);
                convex(i)
                    && convex(after)
                    && len(i) < len(before) + 1e-6
                    && len(i) < len(after) + 1e-6
                    && dir(before).dot(dir(after)) < -0.9
            })
            .collect()
    }

    /// The roof built: one asked for over an outline it can't lie on (a
    /// point or a vault over an L) is a plain hip or gable roof.
    pub fn built(&self) -> MassRoof {
        match self.roof {
            MassRoof::Pyramid if self.apex().is_none() => MassRoof::Hip,
            MassRoof::Arch if !is_convex(&self.outline) => MassRoof::Gable,
            r => r,
        }
    }

    /// A pyramid's point in plan and its nearest side, if every side sees
    /// it.
    fn apex(&self) -> Option<(DVec2, f64)> {
        let o = &self.outline;
        let n = o.len();
        let a2 = polygon::signed_area2(o);
        let c = (0..n)
            .map(|i| (o[i] + o[(i + 1) % n]) * o[i].perp_dot(o[(i + 1) % n]))
            .sum::<DVec2>()
            / (3.0 * a2);
        let near = (0..n)
            .map(|i| {
                (o[(i + 1) % n] - o[i])
                    .normalize_or_zero()
                    .perp()
                    .dot(c - o[i])
            })
            .fold(f64::INFINITY, f64::min);
        (near > 1e-3 && c.is_finite()).then_some((c, near))
    }

    /// The roof's surface as flat pieces over the outline grown by
    /// `over`, naught where it meets the walls.
    fn faces(&self, over: f64) -> Vec<RoofFace> {
        let n = self.outline.len();
        let kind = self.built();
        let pitch = self.pitch.clamp(0.0, 85.0);
        if kind == MassRoof::Flat || (pitch < 0.05 && kind != MassRoof::Mansard) {
            return vec![RoofFace {
                outline: members::offset_polygon(&self.outline, over),
                g: DVec2::ZERO,
                c: 0.0,
            }];
        }
        let level = ElementId::default();
        let roof = |shape, pitch| {
            let mut r = Roof::new(level, self.outline.clone(), shape);
            r.pitch = pitch;
            r.overhang = over;
            r.edge = self.edge % n;
            r
        };
        let gabled = |pitch| {
            let mut r = roof(RoofShape::Hip, pitch);
            for (i, end) in self.ends().into_iter().enumerate() {
                if end {
                    r.set_slope(i, RoofSlope::Gable);
                }
            }
            r
        };
        match kind {
            MassRoof::Flat => vec![],
            MassRoof::Shed => roof(RoofShape::Shed, pitch).faces(),
            MassRoof::Hip => roof(RoofShape::Hip, pitch).faces(),
            MassRoof::Gable => gabled(pitch).faces(),
            MassRoof::HalfHip => {
                let mut r = gabled(pitch);
                let faces = r.faces();
                let top = highest(&faces);
                let at = top * self.upright.clamp(0.0, 1.0);
                if at > top - 1e-3 {
                    return faces;
                }
                if is_convex(&self.outline) {
                    for (i, end) in self.ends().into_iter().enumerate() {
                        if end {
                            r.set_slope(i, RoofSlope::HalfHip { pitch, at });
                        }
                    }
                    return r.faces();
                }
                self.clipped_ends(faces, pitch, over)
            }
            MassRoof::Pyramid => {
                let Some((c, near)) = self.apex() else {
                    return vec![];
                };
                let h = near * pitch.to_radians().tan();
                let k = 1.0 + over / near;
                let o = &self.outline;
                (0..n)
                    .map(|i| {
                        let (a, b) = (o[i], o[(i + 1) % n]);
                        let inward = (b - a).normalize_or_zero().perp();
                        let g = inward * (h / inward.dot(c - a));
                        RoofFace {
                            outline: vec![c + (a - c) * k, c + (b - c) * k, c],
                            g,
                            c: -g.dot(a),
                        }
                    })
                    .collect()
            }
            MassRoof::Mansard => self
                .mansard(over)
                .unwrap_or_else(|| gabled(self.upper.clamp(1.0, 85.0)).faces()),
            MassRoof::Arch => {
                let mut r = roof(RoofShape::Gable, pitch);
                let side = r.edge;
                let a = self.outline[side];
                let inward = (self.outline[(side + 1) % n] - a)
                    .normalize_or_zero()
                    .perp();
                let span = self
                    .outline
                    .iter()
                    .map(|p| inward.dot(*p - a))
                    .fold(0.0, f64::max);
                // a segment springing at an angle rises half its span
                // times the tangent of half the angle
                let angle = self.pitch.clamp(1.0, 90.0);
                let rise = span / 2.0 * (angle / 2.0).to_radians().tan();
                let first = RoofSlope::arch_strips(rise, span)[0].2;
                r.pitch = first.atan().to_degrees();
                for (i, end) in self.ends().into_iter().enumerate() {
                    if !end {
                        r.set_slope(i, RoofSlope::Arch { rise, span });
                    }
                }
                r.faces()
            }
        }
    }

    /// The tips of a winged gable roof's ridges cut off by hips.
    fn clipped_ends(&self, mut faces: Vec<RoofFace>, pitch: f64, over: f64) -> Vec<RoofFace> {
        let o = &self.outline;
        let n = o.len();
        let tan = pitch.to_radians().tan();
        for i in (0..n).filter(|i| self.ends()[*i]) {
            let (a, b) = (o[i], o[(i + 1) % n]);
            let along = (b - a).normalize_or_zero();
            let inward = along.perp();
            // the wing's own ridge at its tip
            let at = a.distance(b) / 2.0 * tan * self.upright.clamp(0.0, 1.0);
            let g = inward * tan;
            let c = at - g.dot(a);
            // the slopes either side of the wing reach its end
            let end = a - inward * over;
            let sides: Vec<usize> = (0..faces.len())
                .filter(|&k| {
                    let f = &faces[k];
                    f.g.dot(along).abs() > 1e-6
                        && f.g.dot(inward).abs() < 1e-6 * tan.max(1.0)
                        && f.outline
                            .iter()
                            .filter(|p| {
                                inward.dot(**p - end).abs() < SAME
                                    && (-over - SAME..=a.distance(b) + over + SAME)
                                        .contains(&along.dot(**p - a))
                            })
                            .count()
                            >= 2
                })
                .collect();
            let &[l, r] = &sides[..] else { continue };
            let mut hip: Vec<DVec2> = vec![];
            let mut cut = vec![];
            for k in [l, r] {
                let f = &faces[k];
                let kept = clip_half_plane(&f.outline, f.g - g, c - f.c);
                // where the two planes meet: the new edge's ends
                hip.extend(
                    kept.iter()
                        .filter(|p| (f.z(**p) - g.dot(**p) - c).abs() < 1e-6),
                );
                cut.push(kept);
            }
            if cut.iter().any(|k| k.len() < 3) {
                continue;
            }
            hip.dedup_by(|p, q| p.distance(*q) < SAME);
            let m = hip.iter().copied().sum::<DVec2>() / hip.len().max(1) as f64;
            hip.sort_by(|p, q| (*p - m).to_angle().total_cmp(&(*q - m).to_angle()));
            hip.dedup_by(|p, q| p.distance(*q) < SAME);
            if hip.len() < 3 {
                continue;
            }
            let mut cut = cut.into_iter();
            faces[l].outline = cut.next().unwrap_or_default();
            faces[r].outline = cut.next().unwrap_or_default();
            faces.push(RoofFace { outline: hip, g, c });
        }
        faces
    }

    /// The lower slopes up to the break, the upper ones over it; none when
    /// the lower ones meet before.
    fn mansard(&self, over: f64) -> Option<Vec<RoofFace>> {
        let o = &self.outline;
        let n = o.len();
        let lower = self.pitch.clamp(1.0, 89.0).to_radians().tan();
        let upper = self.upper.clamp(1.0, 85.0).to_radians().tan();
        let h = self.lower_height.max(0.01);
        let run = h / lower;
        let ends = self.ends();
        let eaves = offset_edges(o, &vec![over; n]);
        let by: Vec<f64> = ends
            .iter()
            .map(|e| if *e { 0.0 } else { -(over + run) })
            .collect();
        let inner = offset_edges(&eaves, &by);
        let kept = (0..n).all(|i| {
            let d = |p: &[DVec2]| p[(i + 1) % n] - p[i];
            d(&inner).length() > SAME && d(&inner).dot(d(&eaves)) > 0.0
        });
        if !kept || polygon::self_intersects(&inner, true) {
            return None;
        }
        let plane = |i: usize, t: f64, z: f64, d: f64| {
            let inward = (o[(i + 1) % n] - o[i]).normalize_or_zero().perp();
            (inward * t, z - t * (inward.dot(o[i]) + d))
        };
        let mut out = vec![];
        for i in (0..n).filter(|i| !ends[*i]) {
            let (g, c) = plane(i, lower, 0.0, 0.0);
            let k = (i + 1) % n;
            out.push(RoofFace {
                outline: vec![eaves[i], eaves[k], inner[k], inner[i]],
                g,
                c,
            });
        }
        let speed: Vec<f64> = ends
            .iter()
            .map(|e| if *e { 0.0 } else { 1.0 / upper })
            .collect();
        for f in crate::skeleton::faces(&inner, &speed) {
            let (g, c) = plane(f.edge, upper, h, run);
            out.push(RoofFace {
                outline: f.outline,
                g,
                c,
            });
        }
        Some(out)
    }

    /// The roof's highest point over the base, and where.
    fn top(&self) -> DVec3 {
        let mut best: Vec<DVec2> = vec![];
        let mut z = f64::NEG_INFINITY;
        for f in self.faces(0.0) {
            for p in &f.outline {
                let h = f.z(*p);
                if h > z + SAME {
                    z = h;
                    best.clear();
                }
                if h > z - SAME {
                    best.push(*p);
                }
            }
        }
        // the middle of the ridge
        let (lo, hi) = bounds(&best);
        ((lo + hi) / 2.0).extend(self.wall + z)
    }

    /// The highest point's height over the base.
    pub fn ridge(&self) -> f64 {
        self.top().z
    }

    /// The roof's lowest edge over the base: the walls' height, less what
    /// an overhanging roof runs down past them.
    pub fn eave(&self) -> f64 {
        let low = self
            .faces(self.overhang.max(0.0))
            .iter()
            .flat_map(|f| f.outline.iter().map(|p| f.z(*p)).collect::<Vec<_>>())
            .fold(0.0, f64::min);
        self.wall + low
    }

    /// Sets the slope that puts the highest point `z` over the base (a
    /// mansard's upper one); a flat roof's walls instead.
    pub fn set_ridge(&mut self, z: f64) {
        if self.built() == MassRoof::Flat {
            self.wall = z.max(0.0);
            return;
        }
        let mansard = self.roof == MassRoof::Mansard;
        let (mut lo, mut hi) = match self.built() {
            MassRoof::Mansard => (1.0, self.pitch.max(2.0)),
            MassRoof::Arch => (1.0, 90.0),
            _ => (0.1, 85.0),
        };
        let with = |v: f64| {
            let mut f = self.clone();
            if mansard {
                f.upper = v;
            } else {
                f.pitch = v;
            }
            f
        };
        for _ in 0..50 {
            let mid = (lo + hi) / 2.0;
            if with(mid).ridge() < z {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        *self = with((lo + hi) / 2.0);
    }

    /// The body: walls and roof closed into one solid, or with an
    /// overhang the walls and the roof slab on them.
    pub fn mesh(&self) -> EditMesh {
        let mut out = EditMesh::default();
        let over = self.overhang.max(0.0);
        if over < 1e-3 {
            shell(&mut out, &self.faces(0.0), self.wall, None);
            return out;
        }
        let t = ROOF_THICKNESS.min(self.wall.max(0.02) / 2.0);
        shell(&mut out, &self.faces(0.0), self.wall - t, None);
        shell(&mut out, &self.faces(over), self.wall, Some(t));
        out
    }
}

fn bounds(p: &[DVec2]) -> (DVec2, DVec2) {
    p.iter()
        .fold((DVec2::MAX, DVec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)))
}

fn highest(faces: &[RoofFace]) -> f64 {
    faces
        .iter()
        .flat_map(|f| f.outline.iter().map(move |p| f.z(*p)))
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Adds to `out` a closed body under `faces` lifted by `up`: down to
/// naught, or `thick` thick, its underside following them.
fn shell(out: &mut EditMesh, faces: &[RoofFace], up: f64, thick: Option<f64>) {
    // the faces' corners once each, and the corners of one lying on
    // another's side put into it, so that every side has its match
    let mut pts: Vec<DVec3> = vec![];
    let mut node = |p: DVec2, z: f64| -> usize {
        match pts.iter().position(|q| q.truncate().distance(p) < SAME) {
            Some(i) => i,
            None => {
                pts.push(p.extend(z));
                pts.len() - 1
            }
        }
    };
    let mut loops: Vec<Vec<usize>> = faces
        .iter()
        .map(|f| {
            let mut l: Vec<usize> = f.outline.iter().map(|p| node(*p, f.z(*p) + up)).collect();
            l.dedup();
            while l.len() > 1 && l[0] == l[l.len() - 1] {
                l.pop();
            }
            l
        })
        .collect();
    for l in &mut loops {
        let mut full = vec![];
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            full.push(a);
            let (pa, pb) = (pts[a].truncate(), pts[b].truncate());
            let d = pb - pa;
            let mut on: Vec<(f64, usize)> = (0..pts.len())
                .filter(|k| *k != a && *k != b)
                .filter_map(|k| {
                    let q = pts[k].truncate() - pa;
                    let t = q.dot(d) / d.length_squared();
                    let off = (q - d * t).length();
                    (t > 0.0 && t < 1.0 && off < SAME).then_some((t, k))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            full.extend(on.into_iter().map(|x| x.1));
        }
        *l = full;
    }
    loops.retain(|l| l.len() >= 3);
    // the rim: the sides only one face has, in turn
    let mut sides: std::collections::HashMap<(usize, usize), i32> = Default::default();
    for l in &loops {
        for i in 0..l.len() {
            *sides.entry((l[i], l[(i + 1) % l.len()])).or_default() += 1;
        }
    }
    let next: std::collections::HashMap<usize, usize> = sides
        .keys()
        .filter(|(a, b)| !sides.contains_key(&(*b, *a)))
        .copied()
        .collect();
    let Some(&start) = next.keys().min() else {
        return;
    };
    let mut rim = vec![start];
    while let Some(&k) = next.get(&rim[rim.len() - 1]) {
        if k == start || rim.len() > next.len() {
            break;
        }
        rim.push(k);
    }
    let n = rim.len();
    let plan = |k: usize| pts[k].truncate();
    let corner = |i: usize| {
        let (a, b, c) = (rim[(i + n - 1) % n], rim[i], rim[(i + 1) % n]);
        let (d, e) = (
            (plan(b) - plan(a)).normalize_or_zero(),
            (plan(c) - plan(b)).normalize_or_zero(),
        );
        d.perp_dot(e).abs() > 1e-6 || d.dot(e) < 0.0
    };
    let Some(first) = (0..n).find(|i| corner(*i)) else {
        return;
    };
    rim.rotate_left(first);
    let n = rim.len();
    let is_corner: Vec<bool> = (0..n)
        .map(|i| {
            let (a, b, c) = (rim[(i + n - 1) % n], rim[i], rim[(i + 1) % n]);
            let (d, e) = (
                (plan(b) - plan(a)).normalize_or_zero(),
                (plan(c) - plan(b)).normalize_or_zero(),
            );
            d.perp_dot(e).abs() > 1e-6 || d.dot(e) < 0.0
        })
        .collect();
    let base = out.vertices.len() as u32;
    out.vertices.extend(pts.iter().copied());
    // the vertex under each: the same one where the body has no height
    let mut low: std::collections::HashMap<usize, u32> = Default::default();
    let mut under = |k: usize, out: &mut EditMesh| -> u32 {
        *low.entry(k).or_insert_with(|| {
            let z = thick.map_or(0.0, |t| pts[k].z - t);
            if (pts[k].z - z).abs() < 1e-6 {
                return base + k as u32;
            }
            out.vertices.push(pts[k].truncate().extend(z));
            out.vertices.len() as u32 - 1
        })
    };
    // the underside first, as a plain box has it
    match thick {
        None => {
            let ring: Vec<u32> = (0..n)
                .rev()
                .filter(|i| is_corner[*i])
                .map(|i| under(rim[i], out))
                .collect();
            out.faces.push(ring);
        }
        Some(_) => {
            for l in &loops {
                let f: Vec<u32> = l.iter().rev().map(|k| under(*k, out)).collect();
                out.faces.push(f);
            }
        }
    }
    for l in &loops {
        out.faces.push(l.iter().map(|k| base + *k as u32).collect());
    }
    // the sides, each from corner to corner
    let corners: Vec<usize> = (0..n).filter(|i| is_corner[*i]).collect();
    for (c, &i) in corners.iter().enumerate() {
        let j = corners.get(c + 1).copied().unwrap_or(n);
        let run: Vec<usize> = (i..=j).map(|k| rim[k % n]).collect();
        let mut f: Vec<u32> = match thick {
            None => [run[0], run[run.len() - 1]]
                .iter()
                .map(|k| under(*k, out))
                .collect(),
            Some(_) => run.iter().map(|k| under(*k, out)).collect(),
        };
        f.extend(run.iter().rev().map(|k| base + *k as u32));
        f.dedup();
        while f.len() > 1 && f[0] == f[f.len() - 1] {
            f.pop();
        }
        if f.len() >= 3 {
            out.faces.push(f);
        }
    }
    // drop the corners no face uses (the walls' tops of a body without
    // height)
    let mut used = vec![false; out.vertices.len()];
    out.faces
        .iter()
        .flatten()
        .for_each(|v| used[*v as usize] = true);
    if used.iter().any(|u| !u) {
        let mut to = vec![0u32; used.len()];
        let mut kept = vec![];
        for (i, v) in out.vertices.iter().enumerate() {
            if used[i] {
                to[i] = kept.len() as u32;
                kept.push(*v);
            }
        }
        out.vertices = kept;
        out.faces
            .iter_mut()
            .flatten()
            .for_each(|v| *v = to[*v as usize]);
    }
}

impl FreeMesh {
    /// The form driving the mesh; none for a mesh of its own or one edited
    /// by hand since.
    pub fn live_form(&self) -> Option<&MassForm> {
        let f = self.form.as_deref()?;
        let m = f.mesh();
        let same = m.faces == self.mesh.faces
            && m.vertices.len() == self.mesh.vertices.len()
            && m.vertices
                .iter()
                .zip(&self.mesh.vertices)
                .all(|(a, b)| a.distance(*b) < 1e-5);
        same.then_some(f)
    }

    /// Takes up form `f`: the mesh becomes its. A form that makes no body
    /// changes nothing.
    pub fn set_form(&mut self, f: MassForm) -> bool {
        if f.outline.len() < 3
            || polygon::signed_area2(&f.outline) < 1e-3
            || polygon::self_intersects(&f.outline, true)
            || !f.wall.is_finite()
            || f.wall < 0.0
        {
            return false;
        }
        let mesh = f.mesh();
        if mesh.validate().is_err() {
            return false;
        }
        self.mesh = mesh;
        self.form = Some(Box::new(f));
        true
    }

    /// Moves face `face` by `by` in the mesh's own axes. A wall or a flat
    /// top of a mass driven by its form changes the form; any other face
    /// is moved freely.
    pub fn push_face(&mut self, face: usize, by: DVec3) {
        let Some(verts) = self.mesh.faces.get(face).cloned() else {
            return;
        };
        if let Some(mut f) = self.live_form().cloned() {
            let n = self.mesh.face_normal(face);
            let on = |p: DVec2| {
                let at = self.mesh.vertices[verts[0] as usize].truncate();
                n.truncate().dot(p - at).abs() < 1e-3
            };
            let k = f.outline.len();
            if n.z.abs() < 1e-6 {
                let sides: Vec<usize> = (0..k)
                    .filter(|&i| on(f.outline[i]) && on(f.outline[(i + 1) % k]))
                    .collect();
                if let &[i] = &sides[..] {
                    f.outline = pushed(&f.outline, i, by.dot(n));
                    if self.set_form(f) {
                        return;
                    }
                }
            } else if n.z > 0.999 && f.built() == MassRoof::Flat {
                f.wall = (f.wall + by.z).max(0.05);
                if self.set_form(f) {
                    return;
                }
            }
        }
        self.mesh.translate_vertices(&verts, by);
    }
}

/// The outline with side `i` moved out by `by`, its neighbours running on
/// to it.
fn pushed(outline: &[DVec2], i: usize, by: f64) -> Vec<DVec2> {
    let mut off = vec![0.0; outline.len()];
    off[i] = by;
    offset_edges(outline, &off)
}

/// The grips of a mass driven by its form: its corners, its sides, the
/// walls' height and the ridge's.
pub fn grips(model: &Model, m: &FreeMesh) -> Vec<Grip> {
    let Some(f) = m.live_form() else {
        return vec![];
    };
    let base = m.origin + DVec3::Z * m.level.map_or(0.0, |l| members::elevation(model, l));
    let at = |p: DVec3| base + m.to_model(p);
    let o = &f.outline;
    let n = o.len();
    let mut out = vec![];
    let top = f.top();
    if n <= MOST_GRIPS {
        out.extend(o.iter().map(|p| Grip {
            at: at(p.extend(f.wall)),
            how: GripMove::Flat,
        }));
        out.extend((0..n).map(|i| {
            let (a, b) = (o[i], o[(i + 1) % n]);
            let d = m.to_model(-(b - a).normalize_or_zero().perp().extend(0.0));
            Grip {
                at: at(((a + b) / 2.0).extend(f.wall / 2.0)),
                how: GripMove::Along(d.truncate().normalize_or_zero()),
            }
        }));
    }
    // the walls' height where the roof starts from
    let (a, b) = (o[f.edge % n], o[(f.edge + 1) % n]);
    out.push(Grip {
        at: at(((a + b) / 2.0).extend(f.wall)),
        how: GripMove::Vertical,
    });
    if f.built() != MassRoof::Flat {
        out.push(Grip {
            at: at(top),
            how: GripMove::Vertical,
        });
    }
    out
}

/// Grip `i` of [`grips`] moved by `d`, model axes.
pub fn drag_grip(m: &mut FreeMesh, i: usize, d: DVec3, step: f64) -> Result<(), String> {
    let round = |v: f64| {
        if step > 0.0 {
            (v / step).round() * step
        } else {
            v
        }
    };
    let mut f = m.live_form().ok_or("no such handle")?.clone();
    let n = f.outline.len();
    let own = m.to_local(d);
    let shown = if n <= MOST_GRIPS { n } else { 0 };
    let scale = m.scale.abs().max(1e-9);
    if i < shown {
        // along the mass's own sides
        f.outline[i] += DVec2::new(round(own.x * scale), round(own.y * scale)) / scale;
    } else if i < 2 * shown {
        let k = i - shown;
        let out_n = -(f.outline[(k + 1) % n] - f.outline[k])
            .normalize_or_zero()
            .perp();
        let by = round(out_n.dot(own.truncate()) * scale) / scale;
        f.outline = pushed(&f.outline, k, by);
    } else if i == 2 * shown {
        f.wall = (round((f.wall + own.z) * scale) / scale).max(0.0);
    } else {
        let z = round((f.ridge() + own.z) * scale) / scale;
        f.set_ridge(z.max(f.wall + 0.01));
    }
    if m.set_form(f) {
        Ok(())
    } else {
        Err("the outline would cross itself".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outlines() -> Vec<(&'static str, Vec<DVec2>)> {
        let v = |p: &[(f64, f64)]| p.iter().map(|&(x, y)| DVec2::new(x, y)).collect();
        vec![
            (
                "rectangle",
                v(&[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]),
            ),
            (
                "square",
                v(&[(0.0, 0.0), (8.0, 0.0), (8.0, 8.0), (0.0, 8.0)]),
            ),
            (
                "skew",
                v(&[(0.0, 0.0), (12.0, 1.0), (11.0, 8.0), (-1.0, 7.0)]),
            ),
            (
                "L",
                v(&[
                    (0.0, 0.0),
                    (14.0, 0.0),
                    (14.0, 6.0),
                    (7.0, 6.0),
                    (7.0, 13.0),
                    (0.0, 13.0),
                ]),
            ),
            (
                "T",
                v(&[
                    (0.0, 0.0),
                    (16.0, 0.0),
                    (16.0, 7.0),
                    (11.0, 7.0),
                    (11.0, 13.0),
                    (5.0, 13.0),
                    (5.0, 7.0),
                    (0.0, 7.0),
                ]),
            ),
            (
                "U",
                v(&[
                    (0.0, 0.0),
                    (20.0, 0.0),
                    (20.0, 12.0),
                    (14.0, 12.0),
                    (14.0, 6.0),
                    (6.0, 6.0),
                    (6.0, 15.0),
                    (0.0, 15.0),
                ]),
            ),
        ]
    }

    /// Every side of every face is matched by one the other way: a closed
    /// body, seen from outside.
    fn closed(m: &EditMesh) -> bool {
        let mut n: std::collections::HashMap<(u32, u32), i32> = Default::default();
        for f in &m.faces {
            for i in 0..f.len() {
                *n.entry((f[i], f[(i + 1) % f.len()])).or_default() += 1;
            }
        }
        n.iter()
            .all(|((a, b), k)| *k == 1 && n.get(&(*b, *a)) == Some(&1))
    }

    /// The volume under the roof by summing its height over a grid.
    fn under(f: &MassForm) -> f64 {
        let (lo, hi) = bounds(&f.outline);
        let faces = f.faces(0.0);
        const N: usize = 300;
        let cell = (hi - lo) / N as f64;
        let mut v = 0.0;
        for i in 0..N * N {
            let p = lo + cell * DVec2::new((i % N) as f64 + 0.5, (i / N) as f64 + 0.5);
            if let Some(g) = faces.iter().find(|g| polygon::contains(&g.outline, p)) {
                v += (f.wall + g.z(p)) * cell.x * cell.y;
            }
        }
        v
    }

    #[test]
    fn every_roof_over_every_outline_is_a_closed_body_of_its_volume() {
        for (name, o) in outlines() {
            for roof in MassRoof::ALL {
                for wall in [0.0, 3.0] {
                    let form = MassForm {
                        wall,
                        roof,
                        pitch: roof.start_pitch(),
                        ..Default::default()
                    };
                    if wall == 0.0 && roof == MassRoof::Flat {
                        continue;
                    }
                    let m = form.mass(None, &o, 0.0).unwrap();
                    let f = m.live_form().unwrap_or_else(|| panic!("{name} {roof:?}"));
                    assert!(closed(&m.mesh), "{name} {roof:?} wall {wall}: {:?}", m.mesh);
                    let (v, w) = (m.mesh.volume(), under(f));
                    assert!((v - w).abs() < 0.01 * w, "{name} {roof:?} {wall}: {v} {w}");
                    // with eaves: two closed bodies, the roof over the walls
                    let mut g = f.clone();
                    g.overhang = 0.5;
                    if wall > 0.0 {
                        let e = g.mesh();
                        assert!(closed(&e), "{name} {roof:?} with eaves");
                        assert!(e.volume() > v * 0.98, "{name} {roof:?}");
                        assert!(g.eave() <= g.wall + 1e-9);
                    }
                }
            }
        }
    }

    #[test]
    fn known_heights_and_volumes_of_a_plain_house() {
        let o = &outlines()[0].1;
        let of = |roof, pitch| {
            let f = MassForm {
                roof,
                pitch,
                ..Default::default()
            };
            let m = f.mass(None, o, 0.0).unwrap();
            let f = m.live_form().unwrap().clone();
            (f.ridge(), m.mesh.volume())
        };
        let near = |a: (f64, f64), b: (f64, f64)| {
            assert!(
                (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6,
                "{a:?} {b:?}"
            )
        };
        // 12 × 8, walls 3: at 45° the ridge is 4 up
        near(of(MassRoof::Flat, 0.0), (3.0, 288.0));
        near(of(MassRoof::Gable, 45.0), (7.0, 288.0 + 192.0));
        // a hip roof: the gable's less two ends' pyramids
        near(of(MassRoof::Hip, 45.0), (7.0, 288.0 + 64.0 + 256.0 / 3.0));
        near(of(MassRoof::Pyramid, 45.0), (7.0, 288.0 + 128.0));
        near(of(MassRoof::Shed, 45.0), (11.0, 288.0 + 384.0));
        // a half circle over 8 m
        let (h, v) = of(MassRoof::Arch, 90.0);
        assert!((h - 7.0).abs() < 1e-6, "{h}");
        let half = std::f64::consts::PI * 16.0 / 2.0 * 12.0;
        assert!((v - 288.0 - half).abs() < 0.02 * half, "{v}");
    }

    #[test]
    fn a_half_hip_stands_upright_to_its_share_and_keeps_the_ridge() {
        for (name, o) in outlines().into_iter().filter(|o| o.0 != "skew") {
            let vol = |roof| {
                let f = MassForm {
                    roof,
                    ..Default::default()
                };
                let m = f.mass(None, &o, 0.0).unwrap();
                (m.mesh.volume(), m.live_form().unwrap().ridge())
            };
            let (g, h, p) = (
                vol(MassRoof::Gable),
                vol(MassRoof::Hip),
                vol(MassRoof::HalfHip),
            );
            assert!(h.0 < p.0 && p.0 < g.0, "{name}: {h:?} {p:?} {g:?}");
            assert!((p.1 - g.1).abs() < 1e-6, "{name}: {p:?} {g:?}");
        }
    }

    #[test]
    fn the_mass_lies_on_the_outline_drawn_whichever_way_it_turns() {
        for turn in [0.0, 27.0, 200.0] {
            for (name, mut o) in outlines() {
                for p in &mut o {
                    *p = DVec2::from_angle(f64::to_radians(turn)).rotate(*p)
                        + DVec2::new(40.0, -7.0);
                }
                o.reverse();
                let m = MassForm::default().mass(None, &o, 1.5).unwrap();
                for p in &o {
                    let hit = m
                        .mesh
                        .vertices
                        .iter()
                        .any(|v| (m.origin + m.to_model(*v)).distance(p.extend(1.5)) < 1e-6);
                    assert!(hit, "{name} {turn}: {p}");
                }
            }
        }
    }

    #[test]
    fn the_ridge_height_sets_the_slope() {
        for roof in MassRoof::ALL {
            let mut f = MassForm {
                roof,
                pitch: roof.start_pitch(),
                ..Default::default()
            };
            let to = f.ridge() + 0.4;
            f.set_ridge(to);
            assert!((f.ridge() - to).abs() < 1e-6, "{roof:?}: {}", f.ridge());
        }
    }

    #[test]
    fn grips_change_the_numbers_and_a_free_corner_leaves_them() {
        let model = Model::new();
        let o = &outlines()[0].1;
        let mut m = MassForm::default().mass(None, o, 0.0).unwrap();
        let g = grips(&model, &m);
        assert_eq!(g.len(), 4 + 4 + 2);
        // a side out by one metre: the rectangle grows, the ridge with it
        let GripMove::Along(out) = g[4].how else {
            panic!()
        };
        drag_grip(&mut m, 4, out.extend(0.0), 0.0).unwrap();
        let size = m.live_form().unwrap().rectangle().unwrap();
        assert!((size.x * size.y - 12.0 * 9.0).abs() < 1e-6, "{size}");
        // the walls up by half a metre
        drag_grip(&mut m, 8, DVec3::Z * 0.5, 0.0).unwrap();
        assert!((m.live_form().unwrap().wall - 3.5).abs() < 1e-9);
        // a wall's face pushed is its side moved
        let f = (0..m.mesh.faces.len())
            .find(|i| m.mesh.face_normal(*i).x > 0.99)
            .unwrap();
        m.push_face(f, DVec3::X * 2.0);
        assert!((m.live_form().unwrap().rectangle().unwrap().x - 14.0).abs() < 1e-6);
        // a corner pulled freely: the mesh is its own, still closed
        m.mesh.translate_vertices(&[0], DVec3::new(0.2, 0.1, 0.4));
        assert!(m.live_form().is_none() && m.form.is_some() && closed(&m.mesh));
        // and back to the numbers
        let f = m.form.as_deref().unwrap().clone();
        assert!(m.set_form(f) && m.live_form().is_some());
    }

    #[test]
    fn a_mirrored_building_keeps_its_numbers() {
        use crate::transform::{transformed, Xform};
        let model = Model::new();
        for roof in MassRoof::ALL {
            let f = MassForm {
                roof,
                pitch: roof.start_pitch(),
                ..Default::default()
            };
            let mut m = f.mass(None, &outlines()[0].1, 0.0).unwrap();
            m.rotation = 25.0;
            let t = Xform::Stretch {
                center: DVec3::new(3.0, 1.0, 0.0),
                factor: DVec3::new(-1.0, 1.0, 1.0),
            };
            let e = crate::Element::new("m", crate::ElementKind::FreeMesh(m.clone()));
            let e = transformed(&model, &e, &t).unwrap();
            let crate::ElementKind::FreeMesh(new) = &e.kind else {
                panic!()
            };
            assert!(new.live_form().is_some() && closed(&new.mesh), "{roof:?}");
            // every corner where the mirror puts it
            for v in &m.mesh.vertices {
                let want = t.point3(m.origin + m.to_model(*v));
                assert!(
                    new.mesh
                        .vertices
                        .iter()
                        .any(|w| (new.origin + new.to_model(*w)).distance(want) < 1e-6),
                    "{roof:?} {want}"
                );
            }
        }
    }
}
