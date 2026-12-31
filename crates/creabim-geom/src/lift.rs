//! A lift's bodies and its plan: the shaft with its landing openings, the
//! pit and the cap, the machine room, the car at the lowest stop, the doors
//! at every stop, the counterweight or the jack; a vacuum lift's tube.
//! After Lapin BIM's ElevatorBuilder.cs and VacuumLift.cs (MIT License,
//! Copyright (c) 2026 Ciuntuc BIM Studio S.R.L.).

use crate::plan::{Pen, PlanItem};
use crate::scene::slab_mesh;
use crate::TriMesh;
use creabim_core::lift::{
    self, Lift, LiftDrive, LiftLayout, LiftShaft, LiftSide, MachineRoom, CAR_WALL, ROOM_DOOR,
    ROOM_WALL, SLAB, TOP_WALL,
};
use creabim_core::{Element, Model};
use glam::{DVec2, DVec3};
use std::f64::consts::{FRAC_PI_4, TAU};

/// What a part of a lift is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiftPart {
    /// The shaft and the machine room, of the lift's own material.
    Shaft,
    ShaftGlass,
    Car,
    CarGlass,
    Doors,
    /// The counterweight, the jack, a tube's frame.
    Metal,
}

impl LiftPart {
    pub fn is_glass(self) -> bool {
        matches!(self, LiftPart::ShaftGlass | LiftPart::CarGlass)
    }

    pub fn color(self) -> [f32; 3] {
        match self {
            LiftPart::Shaft => [0.78, 0.78, 0.76],
            LiftPart::ShaftGlass | LiftPart::CarGlass => crate::scene::GLASS_COLOR,
            LiftPart::Car => [0.80, 0.81, 0.82],
            LiftPart::Doors => [0.66, 0.68, 0.70],
            LiftPart::Metal => [0.42, 0.44, 0.47],
        }
    }
}

/// An opening in a wall: along it, and up.
type Hole = [f64; 4];

const PANEL: f64 = 0.02;
const STEP: f64 = 0.022;

/// Builds in the lift's own frame, its heights in the model's.
struct Build<'a> {
    lift: &'a Lift,
    lay: &'a LiftLayout,
    out: Vec<(LiftPart, TriMesh)>,
}

/// A box of walls about `c`.
struct Shell {
    c: DVec2,
    /// Half its clear size, and its walls' thickness.
    half: DVec2,
    wall: f64,
    z: (f64, f64),
    /// The thickness of its floor and its cap, inside `z`'s heights.
    slabs: (f64, f64),
}

/// Where the middle of the car is along a side of the shaft.
fn car_along(s: LiftSide, lay: &LiftLayout) -> f64 {
    s.at(1.0, 0.0).dot((lay.car[0] + lay.car[1]) / 2.0)
}

impl Build<'_> {
    fn mesh(&mut self, part: LiftPart) -> &mut TriMesh {
        let i = match self.out.iter().position(|(p, _)| *p == part) {
            Some(i) => i,
            None => {
                self.out.push((part, TriMesh::default()));
                self.out.len() - 1
            }
        };
        &mut self.out[i].1
    }

    fn quad(&mut self, part: LiftPart, q: [DVec3; 4], n: DVec3) {
        let at = |p: DVec3| self.lift.to_plan(p.truncate()).extend(p.z);
        let n = at(n) - at(DVec3::ZERO);
        let q = q.map(at);
        self.mesh(part).add_quad(q, n);
    }

    /// An upright prism over `pts`.
    fn prism(&mut self, part: LiftPart, pts: &[DVec2], z: (f64, f64)) {
        if z.1 - z.0 < 1e-6 {
            return;
        }
        let pts: Vec<DVec2> = pts.iter().map(|p| self.lift.to_plan(*p)).collect();
        let m = slab_mesh(&pts, z.1, z.1 - z.0);
        self.mesh(part).append(&m);
    }

    fn block(&mut self, part: LiftPart, lo: DVec2, hi: DVec2, z: (f64, f64)) {
        self.prism(part, &lift::rect(lo, hi), z);
    }

    /// A block on side `s`: along it, out from the middle, up.
    fn on_side(
        &mut self,
        part: LiftPart,
        s: LiftSide,
        u: (f64, f64),
        v: (f64, f64),
        z: (f64, f64),
    ) {
        let (a, b) = (s.at(u.0, v.0), s.at(u.1, v.1));
        self.block(part, a.min(b), a.max(b), z);
    }

    /// A face standing on side `s` of a box about `c`, `out` from it,
    /// with `holes` left out of it.
    #[allow(clippy::too_many_arguments)]
    fn face(
        &mut self,
        part: LiftPart,
        c: DVec2,
        s: LiftSide,
        half: f64,
        out: f64,
        z: (f64, f64),
        holes: &[Hole],
        outward: bool,
    ) {
        let mut us = vec![-half, half];
        let mut zs = vec![z.0, z.1];
        for h in holes {
            us.extend([h[0], h[1]].map(|u| u.clamp(-half, half)));
            zs.extend([h[2], h[3]].map(|v| v.clamp(z.0, z.1)));
        }
        for v in [&mut us, &mut zs] {
            v.sort_by(f64::total_cmp);
            v.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        }
        let n = s.at(0.0, if outward { 1.0 } else { -1.0 }).extend(0.0);
        for u in us.windows(2) {
            for w in zs.windows(2) {
                let (um, zm) = ((u[0] + u[1]) / 2.0, (w[0] + w[1]) / 2.0);
                if holes
                    .iter()
                    .any(|h| um > h[0] && um < h[1] && zm > h[2] && zm < h[3])
                {
                    continue;
                }
                let p = |u: f64, z: f64| (c + s.at(u, out)).extend(z);
                self.quad(
                    part,
                    [p(u[0], w[0]), p(u[1], w[0]), p(u[1], w[1]), p(u[0], w[1])],
                    n,
                );
            }
        }
    }

    /// Walls round a room with openings in them, with their floor and cap.
    fn shell(&mut self, part: LiftPart, b: &Shell, holes: &dyn Fn(LiftSide) -> Vec<Hole>) {
        let (z0, z1) = b.z;
        let (i0, i1) = (z0 + b.slabs.0, z1 - b.slabs.1);
        let big = b.half + DVec2::splat(b.wall);
        for s in LiftSide::ALL {
            let hs = holes(s);
            let ((ho, oo), (hi, oi)) = (s.reach(big), s.reach(b.half));
            self.face(part, b.c, s, ho, oo, b.z, &hs, true);
            self.face(part, b.c, s, hi, oi, (i0, i1), &hs, false);
            // the openings' reveals
            for h in hs {
                let p = |u: f64, v: f64, z: f64| (b.c + s.at(u, v)).extend(z);
                let side = |u: f64| s.at(u, 0.0).extend(0.0);
                let (lo, hi) = (h[2].max(i0), h[3].min(i1));
                for (u, n) in [(h[0], side(1.0)), (h[1], side(-1.0))] {
                    self.quad(
                        part,
                        [p(u, oi, lo), p(u, oo, lo), p(u, oo, hi), p(u, oi, hi)],
                        n,
                    );
                }
                for (z, n, ends) in [
                    (h[2], DVec3::Z, h[2] > z0 + 1e-6),
                    (h[3], -DVec3::Z, h[3] < z1 - 1e-6),
                ] {
                    if ends {
                        self.quad(
                            part,
                            [
                                p(h[0], oi, z),
                                p(h[1], oi, z),
                                p(h[1], oo, z),
                                p(h[0], oo, z),
                            ],
                            n,
                        );
                    }
                }
            }
        }
        let level = |b: &mut Self, half: DVec2, c: DVec2, z: f64, n: DVec3| {
            let q = lift::rect(c - half, c + half).map(|p| p.extend(z));
            b.quad(part, q, n);
        };
        // its floor and cap whole, or the walls' own ends
        for (z, inner, slab, n) in [
            (z0, i0, b.slabs.0, -DVec3::Z),
            (z1, i1, b.slabs.1, DVec3::Z),
        ] {
            if slab > 0.0 {
                level(self, big, b.c, z, n);
                level(self, b.half, b.c, inner, -n);
                continue;
            }
            for s in LiftSide::ALL {
                // round the corners once: the front and the back whole
                let (len, oo) = s.reach(big);
                let (short, oi) = s.reach(b.half);
                let len = match s {
                    LiftSide::Front | LiftSide::Back => len,
                    _ => short,
                };
                let cut: Vec<Hole> = holes(s)
                    .into_iter()
                    .filter(|h| h[2] < z + 1e-6 && h[3] > z - 1e-6)
                    .collect();
                let mut from = -len;
                let mut runs = vec![];
                for h in &cut {
                    runs.push((from, h[0]));
                    from = h[1];
                }
                runs.push((from, len));
                for (a, e) in runs.into_iter().filter(|(a, e)| e - a > 1e-6) {
                    let p = |u: f64, v: f64| (b.c + s.at(u, v)).extend(z);
                    self.quad(part, [p(a, oi), p(e, oi), p(e, oo), p(a, oo)], n);
                }
            }
        }
    }

    /// The panels of a closed door on side `s` between `from` and further
    /// `dir` out, standing on `z`.
    fn door(&mut self, s: LiftSide, from: f64, dir: f64, z: f64) {
        let mid = car_along(s, self.lay);
        for (i, a, b) in panels(self.lift) {
            let v = from + dir * i as f64 * STEP;
            let v = (v.min(v + dir * PANEL), v.max(v + dir * PANEL));
            let z = (z + 0.005, z + self.lift.door[1]);
            self.on_side(LiftPart::Doors, s, (mid + a, mid + b), v, z);
        }
    }

    /// Part of a tube about the middle: `solid` says where, by angle and
    /// height.
    fn ring(
        &mut self,
        part: LiftPart,
        (r0, r1): (f64, f64),
        angles: &[f64],
        zs: &[f64],
        solid: &dyn Fn(f64, f64) -> bool,
    ) {
        let mut an: Vec<f64> = (0..48).map(|i| f64::from(i) * TAU / 48.0).collect();
        an.extend(angles.iter().map(|a| a.rem_euclid(TAU)));
        let mut zs = zs.to_vec();
        for v in [&mut an, &mut zs] {
            v.sort_by(f64::total_cmp);
            v.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        }
        let n = an.len();
        let span = |i: usize| (an[i], if i + 1 < n { an[i + 1] } else { an[0] + TAU });
        let is = |i: usize, k: isize| {
            if k < 0 || k as usize + 1 >= zs.len() {
                return false;
            }
            let (a, b) = span(i % n);
            solid(
                ((a + b) / 2.0).rem_euclid(TAU),
                (zs[k as usize] + zs[k as usize + 1]) / 2.0,
            )
        };
        let p = |a: f64, r: f64, z: f64| (DVec2::from_angle(a) * r).extend(z);
        for i in 0..n {
            let (a, b) = span(i);
            let out = DVec2::from_angle((a + b) / 2.0).extend(0.0);
            let turn = |a: f64| DVec2::from_angle(a).perp().extend(0.0);
            for k in 0..zs.len().saturating_sub(1) as isize {
                if !is(i, k) {
                    continue;
                }
                let (z0, z1) = (zs[k as usize], zs[k as usize + 1]);
                let wall = |r| [p(a, r, z0), p(b, r, z0), p(b, r, z1), p(a, r, z1)];
                self.quad(part, wall(r1), out);
                if r0 > 1e-6 {
                    self.quad(part, wall(r0), -out);
                }
                let flat = |z| [p(a, r0, z), p(b, r0, z), p(b, r1, z), p(a, r1, z)];
                if !is(i, k - 1) {
                    self.quad(part, flat(z0), -DVec3::Z);
                }
                if !is(i, k + 1) {
                    self.quad(part, flat(z1), DVec3::Z);
                }
                let end = |a| [p(a, r0, z0), p(a, r1, z0), p(a, r1, z1), p(a, r0, z1)];
                if !is(i + n - 1, k) {
                    self.quad(part, end(a), -turn(a));
                }
                if !is(i + 1, k) {
                    self.quad(part, end(b), turn(b));
                }
            }
        }
    }
}

/// A closed door's panels about its middle: how many before it, from, to.
fn panels(l: &Lift) -> Vec<(usize, f64, f64)> {
    let n = l.panels_in() as usize;
    let half = l.door[0] / 2.0;
    if l.centre_opening {
        let per = n / 2;
        let w = half / per as f64;
        return (0..per)
            .flat_map(|i| {
                let a = i as f64 * w;
                [(i, -half + a, -half + a + w), (i, half - a - w, half - a)]
            })
            .collect();
    }
    let w = l.door[0] / n as f64;
    (0..n)
        .map(|i| (i, -half + i as f64 * w, -half + (i + 1) as f64 * w))
        .collect()
}

/// The angle a side of a round lift looks at, in its own frame.
fn angle(s: LiftSide) -> f64 {
    let d = s.at(0.0, 1.0);
    d.y.atan2(d.x)
}

/// How far `a` and `b` are apart round a circle.
fn apart(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

/// The openings of the stops' doors on side `s`.
fn stop_holes(l: &Lift, lay: &LiftLayout, s: LiftSide) -> Vec<Hole> {
    let (mid, half) = (car_along(s, lay), l.door[0] / 2.0);
    lay.stops
        .iter()
        .filter(|x| x.doors.contains(&s))
        .map(|x| [mid - half, mid + half, x.z, x.z + l.door[1]])
        .collect()
}

/// The counterweight's (or the jack's) rectangle in the shaft: its side,
/// along it, out.
fn weight(l: &Lift, lay: &LiftLayout) -> (LiftSide, (f64, f64), (f64, f64)) {
    let s = l.counterweight;
    let (_, out) = s.reach(DVec2::from(lay.clear) / 2.0);
    let car = (lay.car[1] - lay.car[0]) / 2.0;
    let (along, _) = s.reach(car);
    let len = (along * 1.2).min(0.9) / 2.0;
    let mid = car_along(s, lay);
    let thick = match l.drive {
        LiftDrive::Home => 0.06,
        _ => 0.14,
    };
    let v = out
        - if l.drive == LiftDrive::Home {
            0.03
        } else {
            0.06
        };
    (s, (mid - len, mid + len), (v - thick, v))
}

/// The bodies of a lift, in the model.
pub fn parts(model: &Model, l: &Lift) -> Vec<(LiftPart, TriMesh)> {
    let lay = l.layout(model);
    let mut b = Build {
        lift: l,
        lay: &lay,
        out: vec![],
    };
    if l.is_vacuum() {
        vacuum(&mut b);
        return b.out;
    }
    let half = DVec2::from(lay.clear) / 2.0;
    let low = lay.stops.first().map_or(0.0, |s| s.z);
    let holes = |s: LiftSide| stop_holes(l, &lay, s);
    let none = |_: LiftSide| vec![];
    let shell = |c: DVec2, half: DVec2, wall: f64, z: (f64, f64), slabs: (f64, f64)| Shell {
        c,
        half,
        wall,
        z,
        slabs,
    };
    match l.shaft {
        LiftShaft::Drawn => {}
        LiftShaft::Walls => b.shell(
            LiftPart::Shaft,
            &shell(
                DVec2::ZERO,
                half,
                lay.wall,
                (lay.z.0 - SLAB, lay.z.1 + SLAB),
                (SLAB, SLAB),
            ),
            &holes,
        ),
        // glass from the lowest floor up, its pit solid
        LiftShaft::Glass => {
            b.shell(
                LiftPart::Shaft,
                &shell(
                    DVec2::ZERO,
                    half,
                    lay.wall,
                    (lay.z.0 - SLAB, low),
                    (SLAB, 0.0),
                ),
                &none,
            );
            b.shell(
                LiftPart::ShaftGlass,
                &shell(
                    DVec2::ZERO,
                    half,
                    lay.wall,
                    (low, lay.z.1 + lay.wall),
                    (0.0, lay.wall),
                ),
                &holes,
            );
        }
    }
    let door = |on: LiftSide, z: f64| {
        move |s: LiftSide| {
            if s != on {
                return vec![];
            }
            let w = ROOM_DOOR[0] / 2.0;
            vec![[-w, w, z, z + ROOM_DOOR[1]]]
        }
    };
    if lay.room == MachineRoom::Top {
        let z = lay.z.1 + SLAB;
        let room = shell(
            DVec2::ZERO,
            half,
            lay.wall.max(TOP_WALL),
            (z, z + lift::ROOM_HEIGHT + SLAB),
            (0.0, SLAB),
        );
        b.shell(LiftPart::Shaft, &room, &door(LiftSide::Front, z));
    } else if let Some((s, c, half)) = l.beside(&lay) {
        let z = (low, low + lift::ROOM_HEIGHT + ROOM_WALL);
        let room = shell(c, half, ROOM_WALL, z, (0.0, ROOM_WALL));
        b.shell(LiftPart::Shaft, &room, &door(s, low));
    }

    // the car at the lowest stop it opens at
    let served: Vec<_> = lay.stops.iter().filter(|s| !s.doors.is_empty()).collect();
    let z = served.first().map_or(low, |s| s.z);
    let (c, ch) = (
        (lay.car[0] + lay.car[1]) / 2.0,
        (lay.car[1] - lay.car[0]) / 2.0,
    );
    let slab = 0.1;
    let sides = l.door_sides(&lay.stops);
    let car_holes = |s: LiftSide| {
        if !sides.contains(&s) {
            return vec![];
        }
        let w = l.door[0] / 2.0;
        vec![[-w, w, z, z + l.door[1]]]
    };
    let h = l.car[2];
    if l.glass_car {
        let big = ch + DVec2::splat(CAR_WALL);
        b.block(LiftPart::Car, c - big, c + big, (z - slab, z));
        b.block(LiftPart::Car, c - big, c + big, (z + h, z + h + slab));
        b.shell(
            LiftPart::CarGlass,
            &shell(c, ch, CAR_WALL, (z, z + h), (0.0, 0.0)),
            &car_holes,
        );
    } else {
        b.shell(
            LiftPart::Car,
            &shell(c, ch, CAR_WALL, (z - slab, z + h + slab), (slab, slab)),
            &car_holes,
        );
    }
    for s in &sides {
        let (_, out) = s.reach(ch);
        let from = s.at(0.0, 1.0).dot(c) + out + CAR_WALL + 0.005;
        b.door(*s, from, 1.0, z);
    }
    for stop in &served {
        for s in &stop.doors {
            let (_, out) = s.reach(half);
            b.door(*s, out - 0.003, -1.0, stop.z);
        }
    }
    let (s, u, v) = weight(l, &lay);
    match l.drive {
        LiftDrive::Hydraulic => {
            let c = s.at((u.0 + u.1) / 2.0, (v.0 + v.1) / 2.0);
            let ram: Vec<DVec2> = lift::circle(0.08).into_iter().map(|p| p + c).collect();
            b.prism(LiftPart::Metal, &ram, (lay.z.0, z + 0.4));
        }
        // a home lift's guide column
        LiftDrive::Home => b.on_side(LiftPart::Metal, s, u, v, (lay.z.0, lay.z.1 - 0.05)),
        // it hangs high while the car stands low
        _ => {
            let h = (l.travel(model) * 0.3).clamp(1.0, 2.5);
            let top = lay.z.1 - 0.4;
            b.on_side(LiftPart::Metal, s, u, v, (top - h, top));
        }
    }
    b.out
}

/// Half the angle a door takes of a tube of radius `r`.
fn door_half(l: &Lift, r: f64) -> f64 {
    (l.door[0] / 2.0 / r).clamp(0.05, 0.98).asin()
}

fn vacuum(b: &mut Build) {
    let (l, lay) = (b.lift, b.lay);
    let t = l.tube_in();
    let r = t.diameter / 2.0;
    let low = lay.stops.first().map_or(0.0, |s| s.z);
    let top = lay.z.1;
    let half = door_half(l, r);
    let doors: Vec<(f64, f64)> = lay
        .stops
        .iter()
        .flat_map(|s| s.doors.iter().map(move |d| (angle(*d), s.z)))
        .collect();
    // the ring it stands on, the head on top of it
    b.ring(
        LiftPart::Metal,
        (r - 0.03, r + 0.01),
        &[],
        &[low, low + lift::TUBE_RING],
        &|_, _| true,
    );
    b.prism(
        LiftPart::Metal,
        &lift::circle(r + 0.01),
        (top, top + lift::TUBE_HEAD),
    );
    let h = l.door[1];
    let z_of = |z: f64| (z.max(low + lift::TUBE_RING), z + h);
    let mut zs = vec![low + lift::TUBE_RING, top];
    let mut an = vec![];
    for (a, z) in &doors {
        let (z0, z1) = z_of(*z);
        zs.extend([z0, z1]);
        an.extend([a - half, a + half]);
    }
    b.ring(LiftPart::ShaftGlass, (r - 0.01, r), &an, &zs, &|a, z| {
        !doors.iter().any(|(d, at)| {
            let (z0, z1) = z_of(*at);
            apart(a, *d) < half && z > z0 && z < z1
        })
    });
    for (d, z) in &doors {
        let (z0, z1) = z_of(*z);
        let d = *d;
        b.ring(
            LiftPart::Doors,
            (r, r + 0.02),
            &[d - half, d + half],
            &[z0, z1],
            &|a, _| apart(a, d) < half,
        );
    }
    // the cabin at its lowest stop
    let c = t.cabin_in() / 2.0;
    let z = lay
        .stops
        .iter()
        .find(|s| !s.doors.is_empty())
        .map_or(low, |s| s.z)
        + lift::TUBE_RING;
    let sides: Vec<f64> = l.door_sides(&lay.stops).into_iter().map(angle).collect();
    let ch = door_half(l, c);
    let an: Vec<f64> = sides.iter().flat_map(|a| [a - ch, a + ch]).collect();
    b.prism(LiftPart::Car, &lift::circle(c), (z, z + 0.03));
    b.prism(
        LiftPart::Car,
        &lift::circle(c),
        (z + l.car[2] - 0.03, z + l.car[2]),
    );
    b.ring(
        LiftPart::CarGlass,
        (c - 0.01, c),
        &an,
        &[z + 0.03, z + l.car[2] - 0.03],
        &|a, _| sides.iter().all(|s| apart(a, *s) > ch),
    );
    for p in posts(l, lay) {
        let s = DVec2::splat(lift::TUBE_POST / 2.0);
        b.block(LiftPart::Metal, p - s, p + s, (low, top + lift::TUBE_HEAD));
    }
}

/// Where the posts of a tube's frame stand: round it, none in a door.
fn posts(l: &Lift, lay: &LiftLayout) -> Vec<DVec2> {
    let t = l.tube_in();
    let r = t.diameter / 2.0 + lift::TUBE_POST / 2.0;
    let half = door_half(l, t.diameter / 2.0) + lift::TUBE_POST / r;
    let doors: Vec<f64> = l.door_sides(&lay.stops).into_iter().map(angle).collect();
    let n = t.posts.min(12);
    (0..n)
        .map(|i| FRAC_PI_4 + f64::from(i) * TAU / f64::from(n))
        .filter(|a| doors.iter().all(|d| apart(*a, *d) > half))
        .map(|a| DVec2::from_angle(a) * r)
        .collect()
}

/// The whole lift as one body.
pub fn mesh(model: &Model, l: &Lift) -> TriMesh {
    let mut m = TriMesh::default();
    for (_, p) in parts(model, l) {
        m.append(&p);
    }
    m
}

/// The ring of walls between two rectangles about `c`, cut where the gaps
/// (side, from, to) are: its pieces.
fn wall_ring(c: DVec2, half: DVec2, wall: f64, gaps: &[(LiftSide, f64, f64)]) -> Vec<Vec<DVec2>> {
    let big = half + DVec2::splat(wall);
    if gaps.is_empty() {
        let outer = lift::rect(c - big, c + big).to_vec();
        let inner = lift::rect(c - half, c + half).to_vec();
        return vec![creabim_core::polygon::bridged(&outer, &[inner])];
    }
    // round it anticlockwise from the front's left corner, gap to gap
    let mut g: Vec<(usize, f64, f64)> =
        gaps.iter().map(|(s, a, b)| (*s as usize, *a, *b)).collect();
    g.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut out = vec![];
    for (i, from) in g.iter().enumerate() {
        let to = g[(i + 1) % g.len()];
        let p = |s: usize, u: f64, h: DVec2| {
            let s = LiftSide::ALL[s];
            c + s.at(u, s.reach(h).1)
        };
        let corner = |s: usize, h: DVec2| {
            let side = LiftSide::ALL[s];
            c + side.at(side.reach(h).0, side.reach(h).1)
        };
        let mut o = vec![p(from.0, from.2, big)];
        let mut n = vec![p(from.0, from.2, half)];
        let mut s = from.0;
        // on to the next gap, or once round to the same one
        let mut first = true;
        while s != to.0 || (first && to.1 < from.2) {
            o.push(corner(s, big));
            n.push(corner(s, half));
            s = (s + 1) % 4;
            first = false;
        }
        o.push(p(to.0, to.1, big));
        n.push(p(to.0, to.1, half));
        n.reverse();
        o.extend(n);
        out.push(o);
    }
    out
}

/// A hollow body's cut: each loop with the loops right inside it left out.
pub(crate) fn hollow(loops: Vec<Vec<DVec2>>) -> Vec<Vec<DVec2>> {
    use creabim_core::polygon::contains;
    // how many loops each lies in: an odd number, it is a hollow's edge
    let inside = |i: usize, j: usize| i != j && contains(&loops[j], loops[i][0]);
    let depth: Vec<usize> = (0..loops.len())
        .map(|i| (0..loops.len()).filter(|j| inside(i, *j)).count())
        .collect();
    (0..loops.len())
        .filter(|i| depth[*i] % 2 == 0)
        .map(|i| {
            let holes: Vec<Vec<DVec2>> = (0..loops.len())
                .filter(|j| depth[*j] == depth[i] + 1 && inside(*j, i))
                .map(|j| loops[j].clone())
                .collect();
            if holes.is_empty() {
                loops[i].clone()
            } else {
                creabim_core::polygon::bridged(&loops[i], &holes)
            }
        })
        .collect()
}

/// The plan of a lift cut at height `cut` of a storey from `storey.0` up;
/// stops up to `storey.1` (the next one's floor) are shown over the cut.
pub fn plan_items(
    model: &Model,
    e: &Element,
    l: &Lift,
    cut: f64,
    storey: (f64, f64),
) -> Vec<PlanItem> {
    let mut items: Vec<PlanItem> = vec![];
    let (z0, z1) = l.span(model);
    // its cap seen from above, under the cut
    if cut >= z1 && z1 > storey.0 + 1e-6 {
        items.push(PlanItem::Polygon {
            id: e.id,
            pen: Pen::Projection,
            points: l.outline(model),
        });
    }
    if cut <= z0 || cut >= z1 {
        return items;
    }
    let ceiling = storey.1;
    let lay = l.layout(model);
    let at = |pts: &[DVec2]| pts.iter().map(|p| l.to_plan(*p)).collect::<Vec<_>>();
    let ring = |items: &mut Vec<PlanItem>, pen: Pen, pts: &[DVec2]| {
        items.push(PlanItem::Polygon {
            id: e.id,
            pen,
            points: at(pts),
        });
    };
    let line = |items: &mut Vec<PlanItem>, pen: Pen, a: DVec2, b: DVec2| {
        items.push(PlanItem::Line {
            id: e.id,
            pen,
            a: l.to_plan(a),
            b: l.to_plan(b),
        });
    };
    // a closed shape in lines, for a pen that must not fill
    let lines = |items: &mut Vec<PlanItem>, pen: Pen, pts: &[DVec2]| {
        for (i, a) in pts.iter().enumerate() {
            line(items, pen, *a, pts[(i + 1) % pts.len()]);
        }
    };
    let block = |s: LiftSide, u: (f64, f64), v: (f64, f64)| {
        let (a, b) = (s.at(u.0, v.0), s.at(u.1, v.1));
        lift::rect(a.min(b), a.max(b))
    };
    let half = DVec2::from(lay.clear) / 2.0;
    let w = l.door[0] / 2.0;
    let is_cut = |z: f64| z <= cut + 1e-6 && cut < z + l.door[1];
    let over = |z: f64| z > cut && z < ceiling - 1e-6;
    let doors: Vec<(LiftSide, f64)> = lay
        .stops
        .iter()
        .flat_map(|s| s.doors.iter().map(move |d| (*d, s.z)))
        .collect();

    if l.is_vacuum() {
        let r = l.tube_in().diameter / 2.0;
        let c = l.tube_in().cabin_in() / 2.0;
        ring(&mut items, Pen::Symbol, &lift::circle(r));
        ring(&mut items, Pen::Symbol, &lift::circle(c));
        let d = c * std::f64::consts::FRAC_1_SQRT_2;
        line(&mut items, Pen::Symbol, DVec2::splat(-d), DVec2::splat(d));
        line(
            &mut items,
            Pen::Symbol,
            DVec2::new(-d, d),
            DVec2::new(d, -d),
        );
        for p in posts(l, &lay) {
            let s = DVec2::splat(lift::TUBE_POST / 2.0);
            ring(&mut items, Pen::Cut, &lift::rect(p - s, p + s));
        }
        let half = door_half(l, r);
        let arc = |a0: f64, a1: f64, r: f64| -> Vec<DVec2> {
            (0..=12)
                .map(|i| DVec2::from_angle(a0 + (a1 - a0) * f64::from(i) / 12.0) * r)
                .collect()
        };
        for (s, z) in &doors {
            let (a, now) = (angle(*s), is_cut(*z));
            if !now && !over(*z) {
                continue;
            }
            let pen = if now { Pen::Symbol } else { Pen::Overhead };
            let mut panel = arc(a - half, a + half, r + 0.02);
            panel.extend(arc(a + half, a - half, r));
            lines(&mut items, pen, &panel);
            if l.tube_in().swing {
                // its leaf open, the way it turns
                let hinge = DVec2::from_angle(a - half) * r;
                let shut = DVec2::from_angle(a + half) * r;
                let wide = hinge.distance(shut);
                let out = DVec2::from_angle(a) * wide;
                line(&mut items, pen, hinge, hinge + out);
                let from = (shut - hinge).to_angle();
                let turn = (shut - hinge).angle_to(out);
                let way: Vec<DVec2> = (0..=12)
                    .map(|i| hinge + DVec2::from_angle(from + turn * f64::from(i) / 12.0) * wide)
                    .collect();
                for p in way.windows(2) {
                    line(&mut items, pen, p[0], p[1]);
                }
            } else if now {
                // where it slides to
                for p in arc(a + half, a + 3.0 * half, r + 0.03).windows(2) {
                    line(&mut items, Pen::Hidden, p[0], p[1]);
                }
            }
        }
        return items;
    }

    let solid = match l.shaft {
        LiftShaft::Glass if cut > lay.stops.first().map_or(0.0, |s| s.z) => Pen::Symbol,
        _ => Pen::Cut,
    };
    // the machine room on the shaft
    if cut > lay.z.1 + SLAB {
        if lay.room == MachineRoom::Top {
            let r = ROOM_DOOR[0] / 2.0;
            let gap = (cut < lay.z.1 + SLAB + ROOM_DOOR[1]).then_some((LiftSide::Front, -r, r));
            let gaps: Vec<_> = gap.into_iter().collect();
            for p in wall_ring(DVec2::ZERO, half, lay.wall.max(TOP_WALL), &gaps) {
                ring(&mut items, Pen::Cut, &p);
            }
        }
        return items;
    }
    if lay.wall > 0.0 {
        let gaps: Vec<_> = doors
            .iter()
            .filter(|(_, z)| is_cut(*z))
            .map(|(s, _)| (*s, car_along(*s, &lay) - w, car_along(*s, &lay) + w))
            .collect();
        for p in wall_ring(DVec2::ZERO, half, lay.wall, &gaps) {
            ring(&mut items, solid, &p);
        }
    }
    let low = lay.stops.first().map_or(0.0, |s| s.z);
    if let Some((s, c, rh)) = l.beside(&lay) {
        if cut > low && cut < low + lift::ROOM_HEIGHT {
            let r = ROOM_DOOR[0] / 2.0;
            let gap = (cut < low + ROOM_DOOR[1]).then_some((s, -r, r));
            let gaps: Vec<_> = gap.into_iter().collect();
            for p in wall_ring(c, rh, ROOM_WALL, &gaps) {
                ring(&mut items, Pen::Cut, &p);
            }
        }
    }
    // the car with its cross, wherever it can pass
    if cut > low && cut < lay.z.1 {
        let (a, b) = (
            lay.car[0] - DVec2::splat(CAR_WALL),
            lay.car[1] + DVec2::splat(CAR_WALL),
        );
        lines(&mut items, Pen::Symbol, &lift::rect(a, b));
        line(&mut items, Pen::Symbol, a, b);
        line(
            &mut items,
            Pen::Symbol,
            DVec2::new(a.x, b.y),
            DVec2::new(b.x, a.y),
        );
    }
    let (s, u, v) = weight(l, &lay);
    if l.drive == LiftDrive::Hydraulic {
        let c = s.at((u.0 + u.1) / 2.0, (v.0 + v.1) / 2.0);
        let ram: Vec<DVec2> = lift::circle(0.08).into_iter().map(|p| p + c).collect();
        lines(&mut items, Pen::Symbol, &ram);
    } else {
        let q = block(s, u, v);
        lines(&mut items, Pen::Symbol, &q);
        line(&mut items, Pen::Symbol, q[0], q[2]);
    }
    let (cc, ch) = (
        (lay.car[0] + lay.car[1]) / 2.0,
        (lay.car[1] - lay.car[0]) / 2.0,
    );
    for (s, z) in &doors {
        let mid = car_along(*s, &lay);
        let (_, out) = s.reach(half);
        let now = is_cut(*z);
        if !now {
            if over(*z) {
                // a half-landing's door over the cut
                let q = block(*s, (mid - w, mid + w), (out, out + lay.wall.max(0.1)));
                lines(&mut items, Pen::Overhead, &q);
                line(&mut items, Pen::Overhead, q[0], q[2]);
                line(&mut items, Pen::Overhead, q[1], q[3]);
            }
            continue;
        }
        // the sill, seen in the wall's opening
        if lay.wall > 0.0 {
            for v in [out, out + lay.wall] {
                line(
                    &mut items,
                    Pen::Projection,
                    s.at(mid - w, v),
                    s.at(mid + w, v),
                );
            }
        }
        let car = s.at(0.0, 1.0).dot(cc) + s.reach(ch).1 + CAR_WALL + 0.005;
        for (from, dir) in [(out - 0.003, -1.0), (car, 1.0)] {
            for (i, a, b) in panels(l) {
                let v = from + dir * i as f64 * STEP;
                let q = block(*s, (mid + a, mid + b), (v, v + dir * PANEL));
                lines(&mut items, Pen::Symbol, &q);
            }
        }
        // where the panels go when it opens
        let n = l.panels_in() as usize;
        let deep = if l.centre_opening { n / 2 } else { n } as f64 * STEP;
        let v = (out - 0.003 - deep, out - 0.003);
        let slides: Vec<(f64, f64)> = if l.centre_opening {
            let by = w / (n / 2) as f64;
            vec![(mid - w - by, mid - w), (mid + w, mid + w + by)]
        } else {
            vec![(mid + w, mid + w + 2.0 * w / n as f64)]
        };
        for u in slides {
            // no further than the shaft's walls
            let end = s.reach(half).0;
            let u = (u.0.max(-end), u.1.min(end));
            if u.1 - u.0 > 1e-6 {
                lines(&mut items, Pen::Hidden, &block(*s, u, v));
            }
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::lift::KINDS;
    use creabim_core::{ElementId, ElementKind, Level, Transaction};

    fn house(n: usize) -> (Model, Vec<ElementId>) {
        let mut m = Model::new();
        let mut ids = vec![];
        for i in 0..n {
            let e = Element::new(
                format!("L{i}"),
                ElementKind::Level(Level {
                    elevation: 3.0 * i as f64,
                    height: 3.0,
                }),
            );
            ids.push(e.id);
            Transaction::new("l").insert(e).apply(&mut m).unwrap();
        }
        (m, ids)
    }

    /// The volume a mesh closes: its faces turned to their normals.
    fn volume(m: &TriMesh) -> f64 {
        m.indices
            .chunks_exact(3)
            .map(|t| {
                let p = |i: usize| glam::Vec3::from(m.positions[t[i] as usize]).as_dvec3();
                let (a, b, c) = (p(0), p(1), p(2));
                let n = glam::Vec3::from(m.normals[t[0] as usize]).as_dvec3();
                let f = (b - a).cross(c - a);
                a.dot(b.cross(c)) / 6.0 * f.dot(n).signum()
            })
            .sum()
    }

    #[test]
    fn the_shaft_is_a_closed_body_with_its_openings_left_out() {
        let (m, l) = house(3);
        let mut lift = Lift::new(l[0], DVec2::new(4.0, 5.0), &KINDS[2]);
        lift.rotation = 30.0;
        lift.set_stop(l[0], 1.5, vec![LiftSide::Back]);
        lift.top_level = Some(l[2]);
        let lay = lift.layout(&m);
        let ps = parts(&m, &lift);
        let shaft = &ps.iter().find(|p| p.0 == LiftPart::Shaft).unwrap().1;
        let [x, y] = lay.clear;
        let t = lay.wall;
        let whole = (x + 2.0 * t) * (y + 2.0 * t) * (lay.z.1 - lay.z.0 + 2.0 * SLAB);
        let inside = x * y * (lay.z.1 - lay.z.0);
        let doors = 4.0 * lift.door[0] * lift.door[1] * t;
        let v = volume(shaft);
        assert!((v - (whole - inside - doors)).abs() < 1e-3, "{v}");
        // the take-off's volume is that of the bodies, whatever its rooms
        for k in KINDS.iter().filter(|k| k.tube.is_none()) {
            let mut lift = Lift::new(l[0], DVec2::ZERO, k);
            lift.top_level = Some(l[2]);
            let body: f64 = parts(&m, &lift)
                .iter()
                .filter(|p| p.0 == LiftPart::Shaft)
                .map(|p| volume(&p.1))
                .sum();
            let said = lift.shaft_volume(&m);
            assert!((body - said).abs() < 1e-3, "{}: {body} {said}", k.label);
        }
    }

    #[test]
    fn every_kind_has_a_body_as_high_as_it_says() {
        let (m, l) = house(4);
        for k in &KINDS {
            let mut lift = Lift::new(l[0], DVec2::ZERO, k);
            lift.top_level = Some(l[3]);
            let b = mesh(&m, &lift).bounds().unwrap();
            let (z0, z1) = lift.span(&m);
            assert!((f64::from(b.0.z) - z0).abs() < 1e-3, "{}", k.label);
            assert!(f64::from(b.1.z) <= z1 + 1e-3, "{}", k.label);
            for (p, m) in parts(&m, &lift) {
                assert!(
                    !m.indices.is_empty() && volume(&m) > 0.0,
                    "{} {p:?}",
                    k.label
                );
            }
        }
    }

    #[test]
    fn a_plan_opens_the_shaft_at_a_stop_and_marks_a_half_landings_door_over_the_cut() {
        let (m, l) = house(3);
        let mut lift = Lift::new(l[0], DVec2::ZERO, &KINDS[2]);
        lift.top_level = Some(l[2]);
        lift.set_stop(l[0], 1.6, vec![LiftSide::Back]);
        lift.set_stop(l[1], 0.0, vec![]);
        let e = Element::new("Lift", ElementKind::Lift(Box::new(lift.clone())));
        let count = |items: &[PlanItem], p: Pen| {
            items
                .iter()
                .filter(|i| match i {
                    PlanItem::Line { pen, .. } | PlanItem::Polygon { pen, .. } => *pen == p,
                    _ => false,
                })
                .count()
        };
        let ground = plan_items(&m, &e, &lift, 1.0, (0.0, 3.0));
        assert_eq!(count(&ground, Pen::Cut), 1);
        assert!(count(&ground, Pen::Overhead) > 0 && count(&ground, Pen::Hidden) > 0);
        // it goes past the first floor: the walls whole, no doors
        let first = plan_items(&m, &e, &lift, 4.0, (3.0, 6.0));
        assert_eq!(count(&first, Pen::Cut), 1);
        assert_eq!(count(&first, Pen::Hidden) + count(&first, Pen::Overhead), 0);
        assert!(plan_items(&m, &e, &lift, 40.0, (39.0, 42.0)).is_empty());
    }

    #[test]
    fn a_hollow_cut_leaves_its_inside_open() {
        let sq = |h: f64| lift::rect(DVec2::splat(-h), DVec2::splat(h)).to_vec();
        let far: Vec<DVec2> = sq(1.0).iter().map(|p| *p + DVec2::X * 9.0).collect();
        let area = |p: &Vec<DVec2>| creabim_core::polygon::signed_area2(p).abs() / 2.0;
        let mut a: Vec<f64> = hollow(vec![sq(2.0), sq(3.0), far, sq(1.0)])
            .iter()
            .map(area)
            .collect();
        a.sort_by(f64::total_cmp);
        assert_eq!(a, [4.0, 4.0, 20.0]);
    }

    #[test]
    fn a_ring_of_walls_leaves_its_gaps() {
        let area = |ps: &[Vec<DVec2>]| {
            ps.iter()
                .map(|p| creabim_core::polygon::signed_area2(p).abs() / 2.0)
                .sum::<f64>()
        };
        let h = DVec2::new(1.0, 1.5);
        let whole = 2.4 * 3.4 - 2.0 * 3.0;
        let r = |g: &[(LiftSide, f64, f64)]| wall_ring(DVec2::ZERO, h, 0.2, g);
        assert!((area(&r(&[])) - whole).abs() < 1e-9);
        let front = (LiftSide::Front, -0.4, 0.5);
        assert!((area(&r(&[front])) - (whole - 0.18)).abs() < 1e-9);
        let left = (LiftSide::Left, -0.4, 0.5);
        let back = (LiftSide::Back, -0.4, 0.5);
        assert!((area(&r(&[front, back])) - (whole - 0.36)).abs() < 1e-9);
        assert!((area(&r(&[left, back])) - (whole - 0.36)).abs() < 1e-9);
        assert_eq!(r(&[left, back, front]).len(), 3);
    }
}
