//! A plane frame (rovinný prútový model), linear and elastic: the
//! stiffness method for straight Bernoulli–Navier members with three
//! unknowns at each node (two displacements and a rotation), hinges at
//! a member's ends by static condensation, uniform loads along members
//! and forces at nodes. What a timber roof's cross frame (väzba krovu)
//! is solved by, as the 2D frame of George's sample (Statika Falusi,
//! 2019, FIN EC "Statická schéma krovu").
//!
//! Units are the caller's own, consistent (m, kN, kN/m², kNm). The x
//! axis runs across the frame, z up; a load's components are global.

#![allow(clippy::needless_range_loop)] // index loops over matrices and dofs

use std::f64::consts::PI;

/// A node: its place and which of (ux, uz, φ) a support holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub x: f64,
    pub z: f64,
    pub fix: [bool; 3],
    /// A spring on (ux, uz, φ) instead, its stiffness; 0 none.
    pub spring: [f64; 3],
}

impl Node {
    pub fn free(x: f64, z: f64) -> Self {
        Self {
            x,
            z,
            fix: [false; 3],
            spring: [0.0; 3],
        }
    }
}

/// A member from node `a` to node `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub a: usize,
    pub b: usize,
    /// Axial and bending stiffness E·A, E·I.
    pub ea: f64,
    pub ei: f64,
    /// A hinge at the start and at the end.
    pub hinge: [bool; 2],
}

/// A load along a member, uniform over its whole length, global
/// components per m of the member's length (+x across, +z up).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineLoad {
    pub member: usize,
    pub qx: f64,
    pub qz: f64,
}

/// A force (and a moment) at a node, global.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NodeLoad {
    pub node: usize,
    pub fx: f64,
    pub fz: f64,
    pub m: f64,
}

/// A force at a point of a member, global components; the point is one
/// of the member's stations (`k` of [`DIVISIONS`] from its start), so the
/// stations of every case line up and a peak under it is never missed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointLoad {
    pub member: usize,
    pub k: usize,
    pub fx: f64,
    pub fz: f64,
}

/// One load case.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Case {
    pub lines: Vec<LineLoad>,
    pub nodes: Vec<NodeLoad>,
    pub points: Vec<PointLoad>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub nodes: Vec<Node>,
    pub members: Vec<Member>,
}

/// What a member carries at a point along it, in its own axes: N
/// (tension +), V and M (sagging +, the member seen from its start to
/// its end with the start on the left), w the displacement square to
/// the member (up from its axis +), u along it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Station {
    /// Distance from the start, m.
    pub s: f64,
    pub n: f64,
    pub v: f64,
    pub m: f64,
    /// Global displacements of the point.
    pub ux: f64,
    pub uz: f64,
}

/// The solution of one case.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solution {
    /// Each node's (ux, uz, φ).
    pub disp: Vec<[f64; 3]>,
    /// Each node's support reaction (Rx, Rz, M) where held, global.
    pub reactions: Vec<[f64; 3]>,
    /// Each member's values at its stations (ends included).
    pub stations: Vec<Vec<Station>>,
}

impl Solution {
    /// `self` + `k` · `o`: the cases combined (they are linear).
    pub fn add_scaled(&mut self, o: &Solution, k: f64) {
        if self.disp.is_empty() {
            *self = o.clone();
            for d in self.disp.iter_mut() {
                *d = [d[0] * k, d[1] * k, d[2] * k];
            }
            for r in self.reactions.iter_mut() {
                *r = [r[0] * k, r[1] * k, r[2] * k];
            }
            for m in self.stations.iter_mut() {
                for s in m.iter_mut() {
                    s.n *= k;
                    s.v *= k;
                    s.m *= k;
                    s.ux *= k;
                    s.uz *= k;
                }
            }
            return;
        }
        for (d, e) in self.disp.iter_mut().zip(&o.disp) {
            for i in 0..3 {
                d[i] += k * e[i];
            }
        }
        for (d, e) in self.reactions.iter_mut().zip(&o.reactions) {
            for i in 0..3 {
                d[i] += k * e[i];
            }
        }
        for (m, n) in self.stations.iter_mut().zip(&o.stations) {
            for (s, t) in m.iter_mut().zip(n) {
                s.n += k * t.n;
                s.v += k * t.v;
                s.m += k * t.m;
                s.ux += k * t.ux;
                s.uz += k * t.uz;
            }
        }
    }
}

/// Stations along each member: ends, and the span cut in this many.
pub const DIVISIONS: usize = 20;

struct Local {
    c: f64,
    s: f64,
    l: f64,
    /// Condensed stiffness and fixed-end forces in the member's axes.
    k: [[f64; 6]; 6],
}

/// The member's full local stiffness, (u1, w1, φ1, u2, w2, φ2).
fn k_full(ea: f64, ei: f64, l: f64) -> [[f64; 6]; 6] {
    let a = ea / l;
    let b = 12.0 * ei / l.powi(3);
    let c = 6.0 * ei / l.powi(2);
    let d = 4.0 * ei / l;
    let e = 2.0 * ei / l;
    [
        [a, 0.0, 0.0, -a, 0.0, 0.0],
        [0.0, b, c, 0.0, -b, c],
        [0.0, c, d, 0.0, -c, e],
        [-a, 0.0, 0.0, a, 0.0, 0.0],
        [0.0, -b, -c, 0.0, b, -c],
        [0.0, c, e, 0.0, -c, d],
    ]
}

/// Fixed-end forces (the forces the ends put on the member's nodes held
/// fast… as loads on the nodes, negated) for a uniform load px along
/// and pw square to the member, local: the member's end reactions.
fn fef(px: f64, pw: f64, l: f64) -> [f64; 6] {
    [
        -px * l / 2.0,
        -pw * l / 2.0,
        -pw * l * l / 12.0,
        -px * l / 2.0,
        -pw * l / 2.0,
        pw * l * l / 12.0,
    ]
}

/// Fixed-end forces as [`fef`] for a force px along and pw square to the
/// member at `a` from its start.
fn fef_point(px: f64, pw: f64, a: f64, l: f64) -> [f64; 6] {
    let b = l - a;
    [
        -px * b / l,
        -pw * b * b * (3.0 * a + b) / l.powi(3),
        -pw * a * b * b / (l * l),
        -px * a / l,
        -pw * a * a * (a + 3.0 * b) / l.powi(3),
        pw * a * a * b / (l * l),
    ]
}

/// Condense out the released dofs `r` (indices into 0..6): K' and f'
/// on the rest, and how to recover them: u_r = -K_rr⁻¹ (f_r + K_rc u_c).
fn condense(k: &[[f64; 6]; 6], f: &[f64; 6], r: &[usize]) -> ([[f64; 6]; 6], [f64; 6]) {
    if r.is_empty() {
        return (*k, *f);
    }
    let n = r.len();
    // K_rr⁻¹ for 1 or 2 dofs
    let inv: Vec<Vec<f64>> = if n == 1 {
        vec![vec![1.0 / k[r[0]][r[0]]]]
    } else {
        let (a, b, c, d) = (k[r[0]][r[0]], k[r[0]][r[1]], k[r[1]][r[0]], k[r[1]][r[1]]);
        let det = a * d - b * c;
        vec![vec![d / det, -b / det], vec![-c / det, a / det]]
    };
    let mut kk = *k;
    let mut ff = *f;
    for i in 0..6 {
        for j in 0..6 {
            let mut s = 0.0;
            for p in 0..n {
                for q in 0..n {
                    s += k[i][r[p]] * inv[p][q] * k[r[q]][j];
                }
            }
            kk[i][j] -= s;
        }
        let mut s = 0.0;
        for p in 0..n {
            for q in 0..n {
                s += k[i][r[p]] * inv[p][q] * f[r[q]];
            }
        }
        ff[i] -= s;
    }
    for &i in r {
        for j in 0..6 {
            kk[i][j] = 0.0;
            kk[j][i] = 0.0;
        }
        ff[i] = 0.0;
    }
    (kk, ff)
}

fn released(m: &Member) -> Vec<usize> {
    let mut r = vec![];
    if m.hinge[0] {
        r.push(2);
    }
    if m.hinge[1] {
        r.push(5);
    }
    r
}

/// Solve a dense symmetric system by Gaussian elimination with partial
/// pivoting; none when it is singular (a mechanism).
fn solve_dense(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    let scale = a
        .iter()
        .enumerate()
        .map(|(i, r)| r[i].abs())
        .fold(0.0, f64::max)
        .max(1e-300);
    for col in 0..n {
        let p = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[p][col].abs() < 1e-11 * scale {
            return None;
        }
        a.swap(col, p);
        b.swap(col, p);
        for row in col + 1..n {
            let f = a[row][col] / a[col][col];
            if f == 0.0 {
                continue;
            }
            for k in col..n {
                a[row][k] -= f * a[col][k];
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= a[i][k] * x[k];
        }
        x[i] = s / a[i][i];
    }
    Some(x)
}

impl Frame {
    fn local(&self, m: &Member) -> Local {
        let (p, q) = (self.nodes[m.a], self.nodes[m.b]);
        let (dx, dz) = (q.x - p.x, q.z - p.z);
        let l = (dx * dx + dz * dz).sqrt().max(1e-9);
        Local {
            c: dx / l,
            s: dz / l,
            l,
            k: k_full(m.ea, m.ei, l),
        }
    }

    /// A node rotation nothing holds: every member at it hinged there,
    /// and no support or spring on it. Held at 0 so the system solves.
    fn idle_rotation(&self, n: usize) -> bool {
        let nd = self.nodes[n];
        if nd.fix[2] || nd.spring[2] > 0.0 {
            return false;
        }
        // every member at it hinged there (or none at all)
        !self
            .members
            .iter()
            .any(|m| (m.a == n && !m.hinge[0]) || (m.b == n && !m.hinge[1]))
    }

    /// The local load components of a global line load on member `m`.
    fn local_load(&self, lc: &Local, ll: &LineLoad) -> (f64, f64) {
        // along: (c, s); square (up from the axis): (-s, c)
        (ll.qx * lc.c + ll.qz * lc.s, -ll.qx * lc.s + ll.qz * lc.c)
    }

    /// Solve the case; none when the frame is a mechanism.
    pub fn solve(&self, case: &Case) -> Option<Solution> {
        let nn = self.nodes.len();
        let dof = 3 * nn;
        let mut kg = vec![vec![0.0; dof]; dof];
        let mut f = vec![0.0; dof];
        let mut fixed_end: Vec<[f64; 6]> = vec![[0.0; 6]; self.members.len()];
        let mut loads_local: Vec<(f64, f64)> = vec![(0.0, 0.0); self.members.len()];
        for ll in &case.lines {
            if let Some(m) = self.members.get(ll.member) {
                let lc = self.local(m);
                let (px, pw) = self.local_load(&lc, ll);
                loads_local[ll.member].0 += px;
                loads_local[ll.member].1 += pw;
            }
        }
        // point loads, local: (a, along, square)
        let mut points_local: Vec<Vec<(f64, f64, f64)>> = vec![vec![]; self.members.len()];
        for pl in &case.points {
            if let Some(m) = self.members.get(pl.member) {
                let lc = self.local(m);
                let ll = LineLoad {
                    member: pl.member,
                    qx: pl.fx,
                    qz: pl.fz,
                };
                let (px, pw) = self.local_load(&lc, &ll);
                let a = lc.l * pl.k.min(DIVISIONS) as f64 / DIVISIONS as f64;
                points_local[pl.member].push((a, px, pw));
            }
        }
        let fe_of = |i: usize, l: f64| -> [f64; 6] {
            let (px, pw) = loads_local[i];
            let mut fe = fef(px, pw, l);
            for &(a, qx, qw) in &points_local[i] {
                let p = fef_point(qx, qw, a, l);
                for j in 0..6 {
                    fe[j] += p[j];
                }
            }
            fe
        };
        let mut kc_all = vec![];
        for (i, m) in self.members.iter().enumerate() {
            let lc = self.local(m);
            let fe = fe_of(i, lc.l);
            let (kc, fc) = condense(&lc.k, &fe, &released(m));
            fixed_end[i] = fc;
            // T: local = T · global
            let t = rot(lc.c, lc.s);
            let kgm = mul(&transpose(&t), &mul(&kc, &t));
            let fgm = mulv(&transpose(&t), &fc);
            let at = [
                3 * m.a,
                3 * m.a + 1,
                3 * m.a + 2,
                3 * m.b,
                3 * m.b + 1,
                3 * m.b + 2,
            ];
            for p in 0..6 {
                for q in 0..6 {
                    kg[at[p]][at[q]] += kgm[p][q];
                }
                // the member's end reactions as loads on the nodes: minus
                f[at[p]] -= fgm[p];
            }
            kc_all.push((kc, lc));
        }
        for nl in &case.nodes {
            if nl.node < nn {
                f[3 * nl.node] += nl.fx;
                f[3 * nl.node + 1] += nl.fz;
                f[3 * nl.node + 2] += nl.m;
            }
        }
        for (i, nd) in self.nodes.iter().enumerate() {
            for d in 0..3 {
                kg[3 * i + d][3 * i + d] += nd.spring[d];
            }
        }
        let k_free = kg.clone();
        // held dofs out
        let mut held = vec![false; dof];
        for (i, nd) in self.nodes.iter().enumerate() {
            for d in 0..3 {
                held[3 * i + d] = nd.fix[d];
            }
            if self.idle_rotation(i) {
                held[3 * i + 2] = true;
            }
        }
        let free: Vec<usize> = (0..dof).filter(|i| !held[*i]).collect();
        let a: Vec<Vec<f64>> = free
            .iter()
            .map(|&i| free.iter().map(|&j| kg[i][j]).collect())
            .collect();
        let b: Vec<f64> = free.iter().map(|&i| f[i]).collect();
        let x = solve_dense(a, b)?;
        let mut u = vec![0.0; dof];
        for (k, &i) in free.iter().enumerate() {
            u[i] = x[k];
        }
        // reactions: K u - f at the held dofs (supports only)
        let mut reactions = vec![[0.0; 3]; nn];
        for (i, nd) in self.nodes.iter().enumerate() {
            for d in 0..3 {
                let row = 3 * i + d;
                let mut r: f64 = (0..dof).map(|j| k_free[row][j] * u[j]).sum();
                r -= f[row];
                if nd.fix[d] {
                    reactions[i][d] = r;
                } else if nd.spring[d] > 0.0 {
                    reactions[i][d] = -nd.spring[d] * u[row];
                }
            }
        }
        // stations
        let mut stations = vec![];
        for (i, m) in self.members.iter().enumerate() {
            let (kc, lc) = &kc_all[i];
            let t = rot(lc.c, lc.s);
            let ug = [
                u[3 * m.a],
                u[3 * m.a + 1],
                u[3 * m.a + 2],
                u[3 * m.b],
                u[3 * m.b + 1],
                u[3 * m.b + 2],
            ];
            let mut ul = mulv(&t, &ug);
            // the hinged ends' own rotations
            let r = released(m);
            let (px, pw) = loads_local[i];
            if !r.is_empty() {
                let fe = fe_of(i, lc.l);
                let k = &lc.k;
                let c: Vec<usize> = (0..6).filter(|j| !r.contains(j)).collect();
                let rhs: Vec<f64> = r
                    .iter()
                    .map(|&p| -(fe[p] + c.iter().map(|&q| k[p][q] * ul[q]).sum::<f64>()))
                    .collect();
                let kr: Vec<Vec<f64>> = r
                    .iter()
                    .map(|&p| r.iter().map(|&q| k[p][q]).collect())
                    .collect();
                if let Some(sol) = solve_dense(kr, rhs) {
                    for (j, &p) in r.iter().enumerate() {
                        ul[p] = sol[j];
                    }
                }
            }
            // end forces on the member, local
            let mut fl = [0.0; 6];
            for p in 0..6 {
                fl[p] = fixed_end[i][p] + (0..6).map(|q| kc[p][q] * ul[q]).sum::<f64>();
            }
            let l = lc.l;
            let ei = m.ei.max(1e-12);
            let ea = m.ea.max(1e-12);
            let mut st = vec![];
            for k in 0..=DIVISIONS {
                let s = l * k as f64 / DIVISIONS as f64;
                let mut n = -(fl[0] + px * s);
                let mut v = fl[1] + pw * s;
                let mut mm = -fl[2] + fl[1] * s + pw * s * s / 2.0;
                // the point loads: past one its force is in; at it the
                // side towards the end is taken (the larger shear there)
                let mut w_p = 0.0;
                let mut u_p = 0.0;
                for &(a, qx, qw) in &points_local[i] {
                    let b = l - a;
                    if s >= a - 1e-9 {
                        n -= qx;
                        v += qw;
                        mm += qw * (s - a);
                    }
                    // the fixed-ended member's own displacement under it
                    if s <= a {
                        w_p += qw * b * b * s * s * (3.0 * a * l - (3.0 * a + b) * s)
                            / (6.0 * ei * l.powi(3));
                        u_p += qx * b * s / (l * ea);
                    } else {
                        let t = l - s;
                        w_p += qw * a * a * t * t * (3.0 * b * l - (3.0 * b + a) * t)
                            / (6.0 * ei * l.powi(3));
                        u_p += qx * a * t / (l * ea);
                    }
                }
                // displacement: Hermite of the end values + the load's own
                let xi = s / l;
                let h1 = 1.0 - 3.0 * xi * xi + 2.0 * xi.powi(3);
                let h2 = l * (xi - 2.0 * xi * xi + xi.powi(3));
                let h3 = 3.0 * xi * xi - 2.0 * xi.powi(3);
                let h4 = l * (-xi * xi + xi.powi(3));
                let w = h1 * ul[1]
                    + h2 * ul[2]
                    + h3 * ul[4]
                    + h4 * ul[5]
                    + pw * s * s * (l - s) * (l - s) / (24.0 * ei)
                    + w_p;
                let ua = ul[0] * (1.0 - xi) + ul[3] * xi + px * s * (l - s) / (2.0 * ea) + u_p;
                st.push(Station {
                    s,
                    n,
                    v,
                    m: mm,
                    ux: ua * lc.c - w * lc.s,
                    uz: ua * lc.s + w * lc.c,
                });
            }
            stations.push(st);
        }
        let disp = (0..nn)
            .map(|i| [u[3 * i], u[3 * i + 1], u[3 * i + 2]])
            .collect();
        Some(Solution {
            disp,
            reactions,
            stations,
        })
    }
}

fn rot(c: f64, s: f64) -> [[f64; 6]; 6] {
    let mut t = [[0.0; 6]; 6];
    for o in [0, 3] {
        t[o][o] = c;
        t[o][o + 1] = s;
        t[o + 1][o] = -s;
        t[o + 1][o + 1] = c;
        t[o + 2][o + 2] = 1.0;
    }
    t
}

fn transpose(a: &[[f64; 6]; 6]) -> [[f64; 6]; 6] {
    let mut t = [[0.0; 6]; 6];
    for i in 0..6 {
        for j in 0..6 {
            t[i][j] = a[j][i];
        }
    }
    t
}

fn mul(a: &[[f64; 6]; 6], b: &[[f64; 6]; 6]) -> [[f64; 6]; 6] {
    let mut c = [[0.0; 6]; 6];
    for i in 0..6 {
        for j in 0..6 {
            c[i][j] = (0..6).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    c
}

fn mulv(a: &[[f64; 6]; 6], v: &[f64; 6]) -> [f64; 6] {
    let mut c = [0.0; 6];
    for i in 0..6 {
        c[i] = (0..6).map(|k| a[i][k] * v[k]).sum();
    }
    c
}

/// Euler's critical force of a pin-ended strut, for checks by hand.
pub fn euler(ei: f64, l: f64) -> f64 {
    PI * PI * ei / (l * l)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pinned(x: f64, z: f64) -> Node {
        Node {
            x,
            z,
            fix: [true, true, false],
            spring: [0.0; 3],
        }
    }
    fn roller(x: f64, z: f64) -> Node {
        Node {
            x,
            z,
            fix: [false, true, false],
            spring: [0.0; 3],
        }
    }

    #[test]
    fn a_simple_beam_carries_ql2_over_8() {
        let (l, q, ei) = (4.0, 2.0, 1000.0);
        let fr = Frame {
            nodes: vec![pinned(0.0, 0.0), roller(l, 0.0)],
            members: vec![Member {
                a: 0,
                b: 1,
                ea: 1e6,
                ei,
                hinge: [false; 2],
            }],
        };
        let case = Case {
            lines: vec![LineLoad {
                member: 0,
                qx: 0.0,
                qz: -q,
            }],
            nodes: vec![],
            points: vec![],
        };
        let s = fr.solve(&case).unwrap();
        let mid = s.stations[0][DIVISIONS / 2];
        assert!((mid.m - q * l * l / 8.0).abs() < 1e-9, "{}", mid.m);
        assert!(mid.v.abs() < 1e-9);
        // 5 q l⁴ / 384 EI down
        let w = 5.0 * q * l.powi(4) / (384.0 * ei);
        assert!((mid.uz + w).abs() < 1e-9, "{} {}", mid.uz, w);
        assert!((s.reactions[0][1] - q * l / 2.0).abs() < 1e-9);
        assert!((s.reactions[1][1] - q * l / 2.0).abs() < 1e-9);
        // the start's shear q l / 2 up
        assert!(
            (s.stations[0][0].v - (-q * l / 2.0)).abs() < 1e-9
                || (s.stations[0][0].v - q * l / 2.0).abs() < 1e-9
        );
    }

    /// A force anywhere in a span: P a b / L under it, the reactions
    /// P b / L and P a / L, and P L³ / 48 EI under it at mid-span.
    #[test]
    fn a_point_load_in_a_span_gives_pab_over_l() {
        let (l, p, ei) = (5.0, 1.0, 800.0);
        let beam = |hinged: bool| Frame {
            nodes: if hinged {
                // fixed ends, the member hinged at both: still simple
                vec![
                    Node {
                        x: 0.0,
                        z: 0.0,
                        fix: [true; 3],
                        spring: [0.0; 3],
                    },
                    Node {
                        x: l,
                        z: 0.0,
                        fix: [false, true, true],
                        spring: [0.0; 3],
                    },
                ]
            } else {
                vec![pinned(0.0, 0.0), roller(l, 0.0)]
            },
            members: vec![Member {
                a: 0,
                b: 1,
                ea: 1e6,
                ei,
                hinge: [hinged; 2],
            }],
        };
        for hinged in [false, true] {
            let fr = beam(hinged);
            for k in [4, DIVISIONS / 2, 15] {
                let a = l * k as f64 / DIVISIONS as f64;
                let b = l - a;
                let case = Case {
                    points: vec![PointLoad {
                        member: 0,
                        k,
                        fx: 0.0,
                        fz: -p,
                    }],
                    ..Default::default()
                };
                let s = fr.solve(&case).unwrap();
                let at = s.stations[0][k];
                assert!((at.m - p * a * b / l).abs() < 1e-9, "{} {}", at.m, k);
                assert!((s.reactions[0][1] - p * b / l).abs() < 1e-9);
                assert!((s.reactions[1][1] - p * a / l).abs() < 1e-9);
                // the moment is linear on either side, nought at the ends
                assert!(s.stations[0][0].m.abs() < 1e-9);
                assert!(s.stations[0][DIVISIONS].m.abs() < 1e-9);
                if k == DIVISIONS / 2 {
                    let w = p * l.powi(3) / (48.0 * ei);
                    assert!((at.uz + w).abs() < 1e-9, "{} {}", at.uz, w);
                }
            }
        }
    }

    /// A force on a sloping member as on the same member cut there with
    /// a node under the force.
    #[test]
    fn a_point_load_on_a_slope_matches_a_node_there() {
        let (dx, dz) = (4.0, 2.0);
        let k = 6;
        let t = k as f64 / DIVISIONS as f64;
        let whole = Frame {
            nodes: vec![pinned(0.0, 0.0), pinned(dx, dz)],
            members: vec![Member {
                a: 0,
                b: 1,
                ea: 5e5,
                ei: 900.0,
                hinge: [false; 2],
            }],
        };
        let cut = Frame {
            nodes: vec![pinned(0.0, 0.0), Node::free(dx * t, dz * t), pinned(dx, dz)],
            members: vec![
                Member {
                    a: 0,
                    b: 1,
                    ea: 5e5,
                    ei: 900.0,
                    hinge: [false; 2],
                },
                Member {
                    a: 1,
                    b: 2,
                    ea: 5e5,
                    ei: 900.0,
                    hinge: [false; 2],
                },
            ],
        };
        let s1 = whole
            .solve(&Case {
                points: vec![PointLoad {
                    member: 0,
                    k,
                    fx: 0.3,
                    fz: -1.0,
                }],
                ..Default::default()
            })
            .unwrap();
        let s2 = cut
            .solve(&Case {
                nodes: vec![NodeLoad {
                    node: 1,
                    fx: 0.3,
                    fz: -1.0,
                    m: 0.0,
                }],
                ..Default::default()
            })
            .unwrap();
        for i in [0, 2] {
            let j = if i == 0 { 0 } else { 1 };
            for d in 0..2 {
                assert!((s1.reactions[j][d] - s2.reactions[i][d]).abs() < 1e-9);
            }
        }
        let (a, b) = (s1.stations[0][k], s2.stations[0][DIVISIONS]);
        assert!((a.m - b.m).abs() < 1e-9, "{} {}", a.m, b.m);
        assert!((a.uz - b.uz).abs() < 1e-9, "{} {}", a.uz, b.uz);
        assert!((a.ux - b.ux).abs() < 1e-9, "{} {}", a.ux, b.ux);
    }

    #[test]
    fn a_cantilever_hogs() {
        let (l, p) = (2.0, 3.0);
        let fr = Frame {
            nodes: vec![
                Node {
                    x: 0.0,
                    z: 0.0,
                    fix: [true; 3],
                    spring: [0.0; 3],
                },
                Node::free(l, 0.0),
            ],
            members: vec![Member {
                a: 0,
                b: 1,
                ea: 1e6,
                ei: 500.0,
                hinge: [false; 2],
            }],
        };
        let case = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 1,
                fx: 0.0,
                fz: -p,
                m: 0.0,
            }],
            points: vec![],
        };
        let s = fr.solve(&case).unwrap();
        assert!((s.stations[0][0].m + p * l).abs() < 1e-9);
        assert!((s.disp[1][1] + p * l.powi(3) / (3.0 * 500.0)).abs() < 1e-9);
    }

    #[test]
    fn a_three_hinged_rafter_pair_pushes_out_and_a_tie_pulls() {
        // rafters 4 m across, 2 m up, hinged at the ridge, on two pins
        let rafter = |a, b, h: [bool; 2]| Member {
            a,
            b,
            ea: 1e5,
            ei: 100.0,
            hinge: h,
        };
        let fr = Frame {
            nodes: vec![pinned(0.0, 0.0), Node::free(4.0, 2.0), pinned(8.0, 0.0)],
            members: vec![rafter(0, 1, [false, true]), rafter(1, 2, [false; 2])],
        };
        let case = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 1,
                fx: 0.0,
                fz: -10.0,
                m: 0.0,
            }],
            points: vec![],
        };
        let s = fr.solve(&case).unwrap();
        // H = P l / 4 f = 10 · 8 / (4 · 2) = 10
        assert!((s.reactions[0][0] - 10.0).abs() < 1e-6, "{:?}", s.reactions);
        assert!((s.reactions[0][1] - 5.0).abs() < 1e-6);
        // the rafters pressed: N = -√(10² + 5²)
        let n = s.stations[0][5].n;
        assert!((n + (125f64).sqrt()).abs() < 1e-6, "{n}");
        // a tie: the left pin a roller, a member between the feet
        let mut fr2 = fr.clone();
        fr2.nodes[2] = roller(8.0, 0.0);
        fr2.members.push(Member {
            a: 0,
            b: 2,
            ea: 1e5,
            ei: 1.0,
            hinge: [true, true],
        });
        let s2 = fr2.solve(&case).unwrap();
        assert!(
            (s2.stations[2][3].n - 10.0).abs() < 1e-3,
            "{}",
            s2.stations[2][3].n
        );
    }
}
