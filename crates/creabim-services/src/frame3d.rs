//! A space frame (priestorový prútový model), linear and elastic, the
//! way a steel shelter is computed (George 2026-12-07, his sample: Nexis
//! 3D model of a container shelter, Ing. Kostolanský 10/2023): the
//! stiffness method for straight Bernoulli–Navier members with six
//! unknowns at each node (three displacements, three rotations), hinges
//! at a member's ends (the bending moments released) by static
//! condensation, rods that carry only an axial force and, if so set,
//! only tension (iterated: a rod in compression drops out), uniform loads
//! along members and forces at nodes.
//!
//! Mechanics only: no value of a norm. Units are the caller's own,
//! consistent (m, kN, kN/m, kNm). Global z up.
//!
//! A member's local axes: x from its start to its end, z the section's
//! height h (the reference the caller gives, squared to x), y = z × x;
//! Iy is about y (the strong axis of a beam lying with h upright).

#![allow(clippy::needless_range_loop)] // index loops over matrices and dofs

use glam::DVec3;
use std::collections::HashMap;

/// A node: its place and which of (ux, uy, uz, φx, φy, φz) a support
/// holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub p: DVec3,
    pub fix: [bool; 6],
    /// A support's rotational spring on (φx, φy, φz), global axes,
    /// kNm/rad (a semi-rigid column base: STN EN 1993-1-8, 6.3.4); only
    /// on the rotations `fix` leaves free.
    pub spring: [[f64; 3]; 3],
}

impl Node {
    pub fn free(p: DVec3) -> Self {
        Self {
            p,
            fix: [false; 6],
            spring: [[0.0; 3]; 3],
        }
    }

    /// Whether the support takes a force on `dof` (held or sprung).
    pub fn bears(&self, dof: usize) -> bool {
        self.fix[dof] || (dof >= 3 && self.spring[dof - 3].iter().any(|v| *v != 0.0))
    }
}

/// A member from node `a` to node `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Member {
    pub a: usize,
    pub b: usize,
    /// E·A, E·Iy, E·Iz, G·It.
    pub ea: f64,
    pub eiy: f64,
    pub eiz: f64,
    pub gj: f64,
    /// Which way the section's height h points (its local z), global;
    /// squared to the member's axis here.
    pub up: DVec3,
    /// A hinge at the start and at the end: both bending moments
    /// released there.
    pub hinge: [bool; 2],
    /// A rod: only an axial force (hinged both ends, no torsion).
    pub rod: bool,
    /// A rod that only pulls: it drops out where it would be pressed.
    pub tension_only: bool,
}

/// A load along a member, uniform over its whole length: global
/// components per m of the member's length.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineLoad {
    pub member: usize,
    pub q: DVec3,
}

/// A force and a moment at a node, global.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NodeLoad {
    pub node: usize,
    pub f: DVec3,
    pub m: DVec3,
}

/// A force at a point of a member, `at` m from its start, global.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointLoad {
    pub member: usize,
    pub at: f64,
    pub f: DVec3,
}

/// One load case (or a combination's loads, factored).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Case {
    pub lines: Vec<LineLoad>,
    pub nodes: Vec<NodeLoad>,
    pub points: Vec<PointLoad>,
}

impl Case {
    /// `self` + `k` · `o`.
    pub fn add_scaled(&mut self, o: &Case, k: f64) {
        if k == 0.0 {
            return;
        }
        self.lines.extend(o.lines.iter().map(|l| LineLoad {
            member: l.member,
            q: l.q * k,
        }));
        self.nodes.extend(o.nodes.iter().map(|n| NodeLoad {
            node: n.node,
            f: n.f * k,
            m: n.m * k,
        }));
        self.points
            .extend(o.points.iter().map(|p| PointLoad { f: p.f * k, ..*p }));
    }

    /// The loads' resultant force, global.
    pub fn total(&self, f: &Frame) -> DVec3 {
        let mut t = DVec3::ZERO;
        for l in &self.lines {
            if let Some(m) = f.members.get(l.member) {
                t += l.q * f.length(m);
            }
        }
        for n in &self.nodes {
            t += n.f;
        }
        for p in &self.points {
            t += p.f;
        }
        t
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub nodes: Vec<Node>,
    pub members: Vec<Member>,
}

/// What a member carries at a point along it: N (tension +), and the
/// shear forces and moments the part before the point puts on the part
/// after it, in the member's own axes (My + pulls the fibres on −z: a
/// beam lying with z up sags with My +).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Forces {
    pub n: f64,
    pub vy: f64,
    pub vz: f64,
    pub mt: f64,
    pub my: f64,
    pub mz: f64,
}

/// The solution of one case or combination.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solution {
    /// Each node's (ux, uy, uz, φx, φy, φz), global.
    pub disp: Vec<[f64; 6]>,
    /// Each node's support reaction (Rx, Ry, Rz, Mx, My, Mz), global: the
    /// support's force on the frame; zero where nothing holds.
    pub reactions: Vec<[f64; 6]>,
    /// Each member's end forces in its own axes, the node's on the member:
    /// (Fx, Fy, Fz, Mx, My, Mz) at the start, then at the end.
    pub ends: Vec<[f64; 12]>,
    /// Each member's local end displacements (released rotations
    /// recovered).
    pub local: Vec<[f64; 12]>,
    /// Each member's uniform load in its own axes.
    pub q: Vec<DVec3>,
    /// Each member's point loads in its own axes: where (m from its
    /// start) and the force.
    pub points: Vec<Vec<(f64, DVec3)>>,
    /// The members that carry (a tension-only rod pressed is out).
    pub active: Vec<bool>,
    /// Rotations no member holds (every member at the node hinged there):
    /// (node, dof) given a stiffness of nothing worth.
    pub loose: Vec<(usize, usize)>,
    /// Rods only pulling kept going in and out: left as they last were.
    pub unsettled: bool,
}

/// Why a frame cannot be solved.
#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// Nothing holds the frame where it could move (a mechanism): the
    /// node and the displacement (0 ux, 1 uy, 2 uz).
    Mechanism { node: usize, dof: usize },
    /// Rods only pulling never settled.
    NoSettle,
}

/// A member's length, its local axes (rows: x, y, z in global terms).
fn axes(f: &Frame, m: &Member) -> (f64, [DVec3; 3]) {
    let a = f.nodes[m.a].p;
    let b = f.nodes[m.b].p;
    let l = a.distance(b);
    let ex = if l > 1e-12 { (b - a) / l } else { DVec3::X };
    let mut ez = m.up - ex * m.up.dot(ex);
    if ez.length() < 1e-6 {
        // the reference along the axis: an upright member takes global x,
        // anything else global z
        let r = if ex.z.abs() > 0.9 { DVec3::X } else { DVec3::Z };
        ez = r - ex * r.dot(ex);
    }
    let ez = ez.normalize();
    let ey = ez.cross(ex);
    (l, [ex, ey, ez])
}

type M12 = [[f64; 12]; 12];

/// What a slack rod (pressed, only pulling) keeps of its stiffness.
pub const SLACK: f64 = 1e-6;

/// The local stiffness of a member with both ends fixed.
fn local_k(m: &Member, l: f64) -> M12 {
    let mut k = [[0.0; 12]; 12];
    let ea = m.ea / l;
    k[0][0] = ea;
    k[0][6] = -ea;
    k[6][6] = ea;
    let gj = if m.rod { 0.0 } else { m.gj / l };
    k[3][3] = gj;
    k[3][9] = -gj;
    k[9][9] = gj;
    // bending in the x–y plane (v, φz): E·Iz
    let ei = m.eiz;
    k[1][1] = 12.0 * ei / l.powi(3);
    k[1][5] = 6.0 * ei / l.powi(2);
    k[1][7] = -12.0 * ei / l.powi(3);
    k[1][11] = 6.0 * ei / l.powi(2);
    k[5][5] = 4.0 * ei / l;
    k[5][7] = -6.0 * ei / l.powi(2);
    k[5][11] = 2.0 * ei / l;
    k[7][7] = 12.0 * ei / l.powi(3);
    k[7][11] = -6.0 * ei / l.powi(2);
    k[11][11] = 4.0 * ei / l;
    // bending in the x–z plane (w, φy): E·Iy, φy = −w'
    let ei = m.eiy;
    k[2][2] = 12.0 * ei / l.powi(3);
    k[2][4] = -6.0 * ei / l.powi(2);
    k[2][8] = -12.0 * ei / l.powi(3);
    k[2][10] = -6.0 * ei / l.powi(2);
    k[4][4] = 4.0 * ei / l;
    k[4][8] = 6.0 * ei / l.powi(2);
    k[4][10] = 2.0 * ei / l;
    k[8][8] = 12.0 * ei / l.powi(3);
    k[8][10] = 6.0 * ei / l.powi(2);
    k[10][10] = 4.0 * ei / l;
    for i in 0..12 {
        for j in 0..i {
            k[i][j] = k[j][i];
        }
    }
    k
}

/// The end forces of a member with both ends fixed under a uniform load
/// `q` in its own axes (the nodes' forces on the member).
fn fixed_end(q: DVec3, l: f64) -> [f64; 12] {
    let mut f = [0.0; 12];
    f[0] = -q.x * l / 2.0;
    f[6] = -q.x * l / 2.0;
    f[1] = -q.y * l / 2.0;
    f[7] = -q.y * l / 2.0;
    f[5] = -q.y * l * l / 12.0;
    f[11] = q.y * l * l / 12.0;
    f[2] = -q.z * l / 2.0;
    f[8] = -q.z * l / 2.0;
    f[4] = q.z * l * l / 12.0;
    f[10] = -q.z * l * l / 12.0;
    f
}

/// As [`fixed_end`] for a force `p` (own axes) at `a` from the start.
fn fixed_end_point(p: DVec3, a: f64, l: f64) -> [f64; 12] {
    let a = a.clamp(0.0, l);
    let b = l - a;
    let (l2, l3) = (l * l, l.powi(3));
    let mut f = [0.0; 12];
    f[0] = -p.x * b / l;
    f[6] = -p.x * a / l;
    f[1] = -p.y * b * b * (3.0 * a + b) / l3;
    f[7] = -p.y * a * a * (a + 3.0 * b) / l3;
    f[5] = -p.y * a * b * b / l2;
    f[11] = p.y * a * a * b / l2;
    f[2] = -p.z * b * b * (3.0 * a + b) / l3;
    f[8] = -p.z * a * a * (a + 3.0 * b) / l3;
    f[4] = p.z * a * b * b / l2;
    f[10] = -p.z * a * a * b / l2;
    f
}

/// The local geometric stiffness of a member carrying the axial force
/// `n` (tension +): the consistent one of a Bernoulli–Navier member, or
/// where an end is released (a hinge, a rod) only the chord's turning
/// (P–Δ), the member's own bow left to its buckling check.
fn local_kg(n: f64, l: f64, chord_only: bool) -> M12 {
    let mut k = [[0.0; 12]; 12];
    let c = n / l;
    if chord_only {
        for (a, b) in [(1, 7), (2, 8)] {
            k[a][a] = c;
            k[b][b] = c;
            k[a][b] = -c;
            k[b][a] = -c;
        }
        return k;
    }
    // v, φz (1, 5, 7, 11) and w, φy (2, 4, 8, 10), φy = −w'
    let base = [
        [1.2, l / 10.0, -1.2, l / 10.0],
        [l / 10.0, 2.0 * l * l / 15.0, -l / 10.0, -l * l / 30.0],
        [-1.2, -l / 10.0, 1.2, -l / 10.0],
        [l / 10.0, -l * l / 30.0, -l / 10.0, 2.0 * l * l / 15.0],
    ];
    for (dofs, sign) in [
        ([1, 5, 7, 11], [1.0, 1.0, 1.0, 1.0]),
        ([2, 4, 8, 10], [1.0, -1.0, 1.0, -1.0]),
    ] {
        for i in 0..4 {
            for j in 0..4 {
                k[dofs[i]][dofs[j]] = c * base[i][j] * sign[i] * sign[j];
            }
        }
    }
    k
}

/// The released local dofs of a member.
fn released(m: &Member) -> Vec<usize> {
    let mut r = vec![];
    if m.rod || m.hinge[0] {
        r.extend([4, 5]);
    }
    if m.rod || m.hinge[1] {
        r.extend([10, 11]);
    }
    r
}

/// Solve the small dense system `a`·x = `b` (Gauss, partial pivoting).
fn small_solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-300 {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let k = a[r][c] / a[c][c];
            for j in c..n {
                a[r][j] -= k * a[c][j];
            }
            b[r] -= k * b[c];
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| a[i][j] * x[j]).sum();
        x[i] = (b[i] - s) / a[i][i];
    }
    Some(x)
}

/// A member condensed: its stiffness with the released dofs taken out
/// (rows and columns zero), and how to recover them.
#[derive(Clone, Debug)]
struct Condensed {
    l: f64,
    r: [DVec3; 3],
    k: M12,
    full: M12,
    rel: Vec<usize>,
}

impl Condensed {
    fn of(f: &Frame, m: &Member) -> Self {
        let (l, r) = axes(f, m);
        let full = local_k(m, l);
        let rel = released(m);
        let mut k = full;
        if !rel.is_empty() {
            let keep: Vec<usize> = (0..12).filter(|i| !rel.contains(i)).collect();
            // K' = Kkk − Kkr·Krr⁻¹·Krk, column by column
            for &j in &keep {
                let rhs: Vec<f64> = rel.iter().map(|&r| full[r][j]).collect();
                let krr: Vec<Vec<f64>> = rel
                    .iter()
                    .map(|&a| rel.iter().map(|&b| full[a][b]).collect())
                    .collect();
                let x = small_solve(krr, rhs).unwrap_or(vec![0.0; rel.len()]);
                for &i in &keep {
                    let s: f64 = rel.iter().zip(&x).map(|(&r, xv)| full[i][r] * xv).sum();
                    k[i][j] = full[i][j] - s;
                }
            }
            for &i in &rel {
                for j in 0..12 {
                    k[i][j] = 0.0;
                    k[j][i] = 0.0;
                }
            }
        }
        Self { l, r, k, full, rel }
    }

    fn krr_solve(&self, rhs: Vec<f64>) -> Vec<f64> {
        let krr: Vec<Vec<f64>> = self
            .rel
            .iter()
            .map(|&a| self.rel.iter().map(|&b| self.full[a][b]).collect())
            .collect();
        small_solve(krr, rhs).unwrap_or(vec![0.0; self.rel.len()])
    }

    /// The fixed-end forces of a uniform local load and point loads,
    /// condensed.
    fn fixed(&self, q: DVec3, pts: &[(f64, DVec3)]) -> [f64; 12] {
        let f0 = self.fixed_full(q, pts);
        if self.rel.is_empty() {
            return f0;
        }
        let x = self.krr_solve(self.rel.iter().map(|&r| f0[r]).collect());
        let keep: Vec<usize> = (0..12).filter(|i| !self.rel.contains(i)).collect();
        let mut out = f0;
        for &i in &keep {
            let s: f64 = self
                .rel
                .iter()
                .zip(&x)
                .map(|(&r, xv)| self.full[i][r] * xv)
                .sum();
            out[i] = f0[i] - s;
        }
        for &i in &self.rel {
            out[i] = 0.0;
        }
        out
    }

    /// Global → local, a 12-vector.
    fn to_local(&self, g: &[f64; 12]) -> [f64; 12] {
        let mut out = [0.0; 12];
        for blk in 0..4 {
            let v = DVec3::new(g[blk * 3], g[blk * 3 + 1], g[blk * 3 + 2]);
            for i in 0..3 {
                out[blk * 3 + i] = self.r[i].dot(v);
            }
        }
        out
    }

    /// Local → global, a 12-vector.
    fn to_global(&self, l: &[f64; 12]) -> [f64; 12] {
        let mut out = [0.0; 12];
        for blk in 0..4 {
            let v =
                self.r[0] * l[blk * 3] + self.r[1] * l[blk * 3 + 1] + self.r[2] * l[blk * 3 + 2];
            out[blk * 3] = v.x;
            out[blk * 3 + 1] = v.y;
            out[blk * 3 + 2] = v.z;
        }
        out
    }

    /// The member's global stiffness: Tᵀ·k·T.
    fn global_k(&self) -> M12 {
        self.to_global_matrix(&self.k)
    }

    /// A local 12×12 matrix in global terms: Tᵀ·k·T.
    fn to_global_matrix(&self, k: &M12) -> M12 {
        let mut out = [[0.0; 12]; 12];
        // columns of T: unit vectors
        let mut kt = [[0.0; 12]; 12]; // k·T
        for j in 0..12 {
            let mut e = [0.0; 12];
            e[j] = 1.0;
            let tj = self.to_local(&e);
            for i in 0..12 {
                kt[i][j] = (0..12).map(|c| k[i][c] * tj[c]).sum();
            }
        }
        for j in 0..12 {
            let col: [f64; 12] = std::array::from_fn(|i| kt[i][j]);
            let g = self.to_global(&col);
            for i in 0..12 {
                out[i][j] = g[i];
            }
        }
        out
    }

    /// Both ends fixed: the uniform load's and the point loads'.
    fn fixed_full(&self, q: DVec3, pts: &[(f64, DVec3)]) -> [f64; 12] {
        let mut f0 = fixed_end(q, self.l);
        for (a, p) in pts {
            let fp = fixed_end_point(*p, *a, self.l);
            for i in 0..12 {
                f0[i] += fp[i];
            }
        }
        f0
    }

    /// The released rotations from the kept displacements and the load.
    fn recover(&self, u: &mut [f64; 12], q: DVec3, pts: &[(f64, DVec3)]) {
        if self.rel.is_empty() {
            return;
        }
        let f0 = self.fixed_full(q, pts);
        let rhs: Vec<f64> = self
            .rel
            .iter()
            .map(|&r| {
                let s: f64 = (0..12)
                    .filter(|c| !self.rel.contains(c))
                    .map(|c| self.full[r][c] * u[c])
                    .sum();
                -(s + f0[r])
            })
            .collect();
        let x = self.krr_solve(rhs);
        for (&r, v) in self.rel.iter().zip(x) {
            u[r] = v;
        }
    }
}

/// A factorised stiffness (L·D·Lᵀ) of the free dofs.
#[derive(Clone, Debug)]
struct Factor {
    /// Global dof → equation (none where held).
    eq: Vec<Option<usize>>,
    l: Vec<Vec<f64>>,
    d: Vec<f64>,
    loose: Vec<(usize, usize)>,
}

impl Factor {
    fn solve(&self, b: &[f64]) -> Vec<f64> {
        let n = self.d.len();
        let mut y = b.to_vec();
        for i in 0..n {
            let s: f64 = (0..i).map(|j| self.l[i][j] * y[j]).sum();
            y[i] -= s;
        }
        for i in 0..n {
            y[i] /= self.d[i];
        }
        for i in (0..n).rev() {
            let s: f64 = (i + 1..n).map(|j| self.l[j][i] * y[j]).sum();
            y[i] -= s;
        }
        y
    }
}

/// A frame ready to solve many load cases: its members condensed, and
/// a factorisation for each set of rods carrying.
pub struct Solver<'a> {
    pub frame: &'a Frame,
    cond: Vec<Condensed>,
    factors: HashMap<Vec<bool>, Result<Factor, Error>>,
}

impl Frame {
    pub fn length(&self, m: &Member) -> f64 {
        self.nodes[m.a].p.distance(self.nodes[m.b].p)
    }

    /// A member's local axes (x, y, z).
    pub fn axes(&self, i: usize) -> [DVec3; 3] {
        axes(self, &self.members[i]).1
    }

    pub fn solver(&self) -> Solver<'_> {
        Solver {
            frame: self,
            cond: self
                .members
                .iter()
                .map(|m| Condensed::of(self, m))
                .collect(),
            factors: HashMap::new(),
        }
    }

    /// Solve one case (a shortcut for a single use).
    pub fn solve(&self, case: &Case) -> Result<Solution, Error> {
        self.solver().solve(case)
    }
}

impl Solver<'_> {
    fn factor(&mut self, active: &[bool]) -> Result<Factor, Error> {
        if let Some(f) = self.factors.get(active) {
            return f.clone();
        }
        let f = self.build(active);
        self.factors.insert(active.to_vec(), f.clone());
        f
    }

    fn build(&self, active: &[bool]) -> Result<Factor, Error> {
        let fr = self.frame;
        let nd = fr.nodes.len() * 6;
        let mut eq = vec![None; nd];
        let mut n = 0;
        for (i, node) in fr.nodes.iter().enumerate() {
            for d in 0..6 {
                if !node.fix[d] {
                    eq[i * 6 + d] = Some(n);
                    n += 1;
                }
            }
        }
        let mut k = vec![vec![0.0; n]; n];
        for (mi, m) in fr.members.iter().enumerate() {
            let mut g = self.cond[mi].global_k();
            if !active[mi] {
                // a slack rod: next to nothing, so a frame braced only by
                // slack rods does not fall apart under loads that press
                // them all
                for r in g.iter_mut() {
                    for v in r.iter_mut() {
                        *v *= SLACK;
                    }
                }
            }
            let dofs: Vec<usize> = (0..6)
                .map(|d| m.a * 6 + d)
                .chain((0..6).map(|d| m.b * 6 + d))
                .collect();
            for (i, &gi) in dofs.iter().enumerate() {
                let Some(ei) = eq[gi] else { continue };
                for (j, &gj) in dofs.iter().enumerate() {
                    if let Some(ej) = eq[gj] {
                        k[ei][ej] += g[i][j];
                    }
                }
            }
        }
        // the supports' rotational springs
        for (i, node) in fr.nodes.iter().enumerate() {
            for a in 0..3 {
                for b in 0..3 {
                    let v = node.spring[a][b];
                    if v == 0.0 {
                        continue;
                    }
                    if let (Some(ea), Some(eb)) = (eq[i * 6 + 3 + a], eq[i * 6 + 3 + b]) {
                        k[ea][eb] += v;
                    }
                }
            }
        }
        // the scale of stiffness, for "nothing worth"
        let (mut kt, mut kr) = (0.0f64, 0.0f64);
        for (gi, e) in eq.iter().enumerate() {
            if let Some(e) = e {
                if gi % 6 < 3 {
                    kt = kt.max(k[*e][*e]);
                } else {
                    kr = kr.max(k[*e][*e]);
                }
            }
        }
        let kr = kr.max(1.0);
        let spring = kr * 1e-9;
        let back: Vec<usize> = {
            let mut b = vec![0; n];
            for (gi, e) in eq.iter().enumerate() {
                if let Some(e) = e {
                    b[*e] = gi;
                }
            }
            b
        };
        // L·D·Lᵀ in place; a rotation with no stiffness gets a spring
        let mut loose = vec![];
        let mut d = vec![0.0; n];
        let mut l = vec![vec![0.0; n]; n];
        for j in 0..n {
            let mut djj = k[j][j];
            for p in 0..j {
                djj -= l[j][p] * l[j][p] * d[p];
            }
            let gi = back[j];
            let orig = k[j][j].abs().max(if gi % 6 < 3 { kt } else { kr });
            if djj <= orig * 1e-11 {
                if gi % 6 >= 3 {
                    djj += spring.max(orig * 1e-9);
                    loose.push((gi / 6, gi % 6));
                } else {
                    return Err(Error::Mechanism {
                        node: gi / 6,
                        dof: gi % 6,
                    });
                }
            }
            d[j] = djj;
            l[j][j] = 1.0;
            for i in j + 1..n {
                let mut s = k[i][j];
                for p in 0..j {
                    s -= l[i][p] * l[j][p] * d[p];
                }
                l[i][j] = s / djj;
            }
        }
        Ok(Factor { eq, l, d, loose })
    }

    fn linear(&mut self, case: &Case, active: &[bool]) -> Result<Solution, Error> {
        let fr = self.frame;
        let f = self.factor(active)?;
        let nd = fr.nodes.len() * 6;
        let mut p = vec![0.0; nd];
        for nl in &case.nodes {
            for i in 0..3 {
                p[nl.node * 6 + i] += nl.f[i];
                p[nl.node * 6 + 3 + i] += nl.m[i];
            }
        }
        let mut q = vec![DVec3::ZERO; fr.members.len()];
        for ll in &case.lines {
            if ll.member < q.len() {
                let c = &self.cond[ll.member];
                q[ll.member] += DVec3::new(c.r[0].dot(ll.q), c.r[1].dot(ll.q), c.r[2].dot(ll.q));
            }
        }
        let mut pts: Vec<Vec<(f64, DVec3)>> = vec![vec![]; fr.members.len()];
        for pl in &case.points {
            if pl.member < q.len() {
                let c = &self.cond[pl.member];
                let f = DVec3::new(c.r[0].dot(pl.f), c.r[1].dot(pl.f), c.r[2].dot(pl.f));
                pts[pl.member].push((pl.at.clamp(0.0, c.l), f));
            }
        }
        // a member out still hands its load to its ends (a rod's own
        // weight), as on a simply supported span
        let mut f0s = vec![[0.0; 12]; fr.members.len()];
        for (mi, m) in fr.members.iter().enumerate() {
            if q[mi] == DVec3::ZERO && pts[mi].is_empty() {
                continue;
            }
            let c = &self.cond[mi];
            let f0 = if active[mi] {
                c.fixed(q[mi], &pts[mi])
            } else {
                let mut f = [0.0; 12];
                f[0] = -q[mi].x * c.l / 2.0;
                f[6] = f[0];
                f[1] = -q[mi].y * c.l / 2.0;
                f[7] = f[1];
                f[2] = -q[mi].z * c.l / 2.0;
                f[8] = f[2];
                for (a, p) in &pts[mi] {
                    let b = c.l - a;
                    for (i, v) in [p.x, p.y, p.z].into_iter().enumerate() {
                        f[i] -= v * b / c.l;
                        f[6 + i] -= v * a / c.l;
                    }
                }
                f
            };
            f0s[mi] = f0;
            let g = c.to_global(&f0);
            for d in 0..6 {
                p[m.a * 6 + d] -= g[d];
                p[m.b * 6 + d] -= g[6 + d];
            }
        }
        let n = f.d.len();
        let mut b = vec![0.0; n];
        for (gi, e) in f.eq.iter().enumerate() {
            if let Some(e) = e {
                b[*e] = p[gi];
            }
        }
        let x = f.solve(&b);
        let mut disp = vec![[0.0; 6]; fr.nodes.len()];
        for (gi, e) in f.eq.iter().enumerate() {
            if let Some(e) = e {
                disp[gi / 6][gi % 6] = x[*e];
            }
        }
        let mut ends = vec![[0.0; 12]; fr.members.len()];
        let mut local = vec![[0.0; 12]; fr.members.len()];
        let mut reactions = vec![[0.0; 6]; fr.nodes.len()];
        for (mi, m) in fr.members.iter().enumerate() {
            let c = &self.cond[mi];
            let mut ug = [0.0; 12];
            ug[..6].copy_from_slice(&disp[m.a]);
            ug[6..].copy_from_slice(&disp[m.b]);
            let mut ul = c.to_local(&ug);
            let mut fl = f0s[mi];
            let k = if active[mi] { 1.0 } else { SLACK };
            for i in 0..12 {
                fl[i] += k * (0..12).map(|j| c.k[i][j] * ul[j]).sum::<f64>();
            }
            if active[mi] {
                c.recover(&mut ul, q[mi], &pts[mi]);
            }
            ends[mi] = fl;
            local[mi] = ul;
            let g = c.to_global(&fl);
            for d in 0..6 {
                if fr.nodes[m.a].bears(d) {
                    reactions[m.a][d] += g[d];
                }
                if fr.nodes[m.b].bears(d) {
                    reactions[m.b][d] += g[6 + d];
                }
            }
        }
        for nl in &case.nodes {
            for i in 0..3 {
                if fr.nodes[nl.node].bears(i) {
                    reactions[nl.node][i] -= nl.f[i];
                }
                if fr.nodes[nl.node].bears(3 + i) {
                    reactions[nl.node][3 + i] -= nl.m[i];
                }
            }
        }
        Ok(Solution {
            disp,
            reactions,
            ends,
            local,
            q,
            points: pts,
            active: active.to_vec(),
            loose: f.loose.clone(),
            unsettled: false,
        })
    }

    /// The pairs of tension-only rods crossing each other (an X).
    fn crossed_rods(&self) -> Vec<(usize, usize)> {
        let fr = self.frame;
        let rods: Vec<usize> = (0..fr.members.len())
            .filter(|&i| fr.members[i].tension_only)
            .collect();
        let mut out = vec![];
        for (k, &i) in rods.iter().enumerate() {
            for &j in &rods[k + 1..] {
                let (a0, a1) = (fr.nodes[fr.members[i].a].p, fr.nodes[fr.members[i].b].p);
                let (b0, b1) = (fr.nodes[fr.members[j].a].p, fr.nodes[fr.members[j].b].p);
                let (u, v) = (a1 - a0, b1 - b0);
                let w = a0 - b0;
                let (aa, bb, cc, dd, ee) = (u.dot(u), u.dot(v), v.dot(v), u.dot(w), v.dot(w));
                let den = aa * cc - bb * bb;
                if den <= 1e-12 * aa * cc {
                    continue;
                }
                let s = (bb * ee - cc * dd) / den;
                let t = (aa * ee - bb * dd) / den;
                if !(0.05..=0.95).contains(&s) || !(0.05..=0.95).contains(&t) {
                    continue;
                }
                if (a0 + u * s).distance(b0 + v * t) < 0.05 {
                    out.push((i, j));
                }
            }
        }
        out
    }

    /// The elastic critical load factor αcr of a solved case: the least
    /// factor on its loads at which the frame buckles, from its members'
    /// axial forces (K + αcr·Kg(N))·x = 0, the rods out of it as they
    /// were. None when nothing is pressed or the iteration did not settle.
    pub fn alpha_cr(&mut self, sol: &Solution) -> Option<f64> {
        let fr = self.frame;
        // a slack rod of a crossed pair whose other rod is slack too
        // takes part (unloaded): as the frame sways one of the two pulls
        // and holds it, in either direction; a lone slack rod holds only
        // one way and stays out
        let mut active = sol.active.clone();
        for (i, j) in self.crossed_rods() {
            if !active[i] && !active[j] {
                active[i] = true;
            }
        }
        let f = self.factor(&active).ok()?;
        let n = f.d.len();
        // each member's geometric stiffness, global, with its equations
        let mut parts: Vec<([Option<usize>; 12], M12)> = vec![];
        let mut pressed = false;
        for (mi, m) in fr.members.iter().enumerate() {
            if !active.get(mi).copied().unwrap_or(true) {
                continue;
            }
            let c = &self.cond[mi];
            let nf = if sol.active.get(mi).copied().unwrap_or(true) {
                -sol.ends[mi][0]
            } else {
                0.0
            };
            if nf.abs() < 1e-9 {
                continue;
            }
            pressed |= nf < 0.0;
            let kg = local_kg(nf, c.l, !c.rel.is_empty() || m.rod);
            let g = c.to_global_matrix(&kg);
            let eqs: [Option<usize>; 12] = std::array::from_fn(|i| {
                let node = if i < 6 { m.a } else { m.b };
                f.eq[node * 6 + i % 6]
            });
            parts.push((eqs, g));
        }
        if !pressed || n == 0 {
            return None;
        }
        // y = −Kg·x
        let minus_kg = |x: &[f64]| -> Vec<f64> {
            let mut y = vec![0.0; n];
            for (eqs, g) in &parts {
                for i in 0..12 {
                    let Some(ei) = eqs[i] else { continue };
                    let mut s = 0.0;
                    for j in 0..12 {
                        if let Some(ej) = eqs[j] {
                            s += g[i][j] * x[ej];
                        }
                    }
                    y[ei] -= s;
                }
            }
            y
        };
        // xᵀ·K·x = Σ d·(Lᵀx)²
        let x_k_x = |x: &[f64]| -> f64 {
            (0..n)
                .map(|i| {
                    let t: f64 = x[i] + (i + 1..n).map(|j| f.l[j][i] * x[j]).sum::<f64>();
                    f.d[i] * t * t
                })
                .sum()
        };
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
        let norm = |v: &mut Vec<f64>| {
            let s = dot(v, v).sqrt();
            if s > 0.0 {
                v.iter_mut().for_each(|x| *x /= s);
            }
            s
        };
        // the largest μ = 1/α of K⁻¹·(−Kg): first its size, then shifted
        // by it so that the largest positive one leads
        let mut x: Vec<f64> = (0..n)
            .map(|i| 1.0 + ((i * 7919) % 13) as f64 / 13.0)
            .collect();
        norm(&mut x);
        let mut size = 0.0;
        for _ in 0..60 {
            let mut y = f.solve(&minus_kg(&x));
            size = norm(&mut y);
            x = y;
        }
        if size <= 0.0 {
            return None;
        }
        let mut last = f64::NAN;
        for it in 0..2000 {
            let mut y = f.solve(&minus_kg(&x));
            for i in 0..n {
                y[i] += size * x[i];
            }
            norm(&mut y);
            x = y;
            let kx = x_k_x(&x);
            if kx <= 0.0 {
                return None;
            }
            let mu = dot(&x, &minus_kg(&x)) / kx;
            if it > 20 && ((mu - last).abs() <= 1e-9 * mu.abs().max(1e-12)) {
                last = mu;
                break;
            }
            last = mu;
        }
        (last > 0.0).then_some(1.0 / last)
    }

    /// Solve a case: rods that only pull drop out while pressed and come
    /// back while stretched, until it settles.
    pub fn solve(&mut self, case: &Case) -> Result<Solution, Error> {
        let fr = self.frame;
        let mut active = vec![true; fr.members.len()];
        let mut flips = vec![0u8; fr.members.len()];
        let mut last = None;
        for _ in 0..40 {
            let s = self.linear(case, &active)?;
            let mut changed = false;
            for (mi, m) in fr.members.iter().enumerate() {
                if !m.tension_only || flips[mi] >= 4 {
                    continue;
                }
                if active[mi] {
                    // N at the start: −Fx of the node on the member
                    let n = -s.ends[mi][0];
                    if n < -1e-6 {
                        active[mi] = false;
                        flips[mi] += 1;
                        changed = true;
                    }
                } else {
                    // stretched again: its ends move apart
                    let ex = self.cond[mi].r[0];
                    let da = DVec3::new(s.disp[m.a][0], s.disp[m.a][1], s.disp[m.a][2]);
                    let db = DVec3::new(s.disp[m.b][0], s.disp[m.b][1], s.disp[m.b][2]);
                    if (db - da).dot(ex) > 1e-8 {
                        active[mi] = true;
                        flips[mi] += 1;
                        changed = true;
                    }
                }
            }
            if !changed {
                return Ok(s);
            }
            last = Some(s);
        }
        // a rod that kept going in and out stays as it last was
        match last {
            Some(mut s) => {
                s.unsettled = true;
                Ok(s)
            }
            None => Err(Error::NoSettle),
        }
    }
}

impl Solution {
    /// What member `i` carries at `s` m from its start.
    pub fn forces(&self, i: usize, s: f64) -> Forces {
        let fa = &self.ends[i];
        let q = self.q[i];
        let f = DVec3::new(fa[0], fa[1], fa[2]);
        let m = DVec3::new(fa[3], fa[4], fa[5]);
        // the part after the point on the part before: R = −F − q·s, its
        // moment about the point −(M + (−s,0,0)×F + (−s²/2,0,0)×q)
        let mut r = -f - q * s;
        let mut mr =
            -(m + DVec3::new(-s, 0.0, 0.0).cross(f) + DVec3::new(-s * s / 2.0, 0.0, 0.0).cross(q));
        // the point loads before it (at it: taken, the side towards the end)
        for (a, p) in self.points.get(i).map(|v| v.as_slice()).unwrap_or(&[]) {
            if s >= a - 1e-9 {
                r -= *p;
                mr -= DVec3::new(a - s, 0.0, 0.0).cross(*p);
            }
        }
        Forces {
            n: r.x,
            vy: -r.y,
            vz: -r.z,
            mt: -mr.x,
            my: -mr.y,
            mz: -mr.z,
        }
    }

    /// Member `i`'s deflection at `s` from the line between its ends, in
    /// its own y and z, m.
    pub fn deflection(&self, f: &Frame, i: usize, s: f64) -> (f64, f64) {
        let m = &f.members[i];
        if m.rod {
            return (0.0, 0.0);
        }
        let l = f.length(m).max(1e-9);
        let u = &self.local[i];
        let x = (s / l).clamp(0.0, 1.0);
        let n2 = l * (x - 2.0 * x * x + x.powi(3));
        let n4 = l * (-x * x + x.powi(3));
        let q = self.q[i];
        let part = |qv: f64, ei: f64| {
            if ei > 0.0 {
                qv * s * s * (l - s).powi(2) / (24.0 * ei)
            } else {
                0.0
            }
        };
        // a point load's own, both ends fixed
        let point = |pv: f64, a: f64, ei: f64| {
            if ei <= 0.0 {
                return 0.0;
            }
            let b = l - a;
            if s <= a {
                pv * b * b * s * s * (3.0 * a * l - (3.0 * a + b) * s) / (6.0 * ei * l.powi(3))
            } else {
                let t = l - s;
                pv * a * a * t * t * (3.0 * b * l - (3.0 * b + a) * t) / (6.0 * ei * l.powi(3))
            }
        };
        let (mut pv, mut pw) = (0.0, 0.0);
        for (a, p) in self.points.get(i).map(|v| v.as_slice()).unwrap_or(&[]) {
            pv += point(p.y, *a, m.eiz);
            pw += point(p.z, *a, m.eiy);
        }
        // v with φz = v', w with φy = −w'; the chord's part taken off
        let v = n2 * u[5] + n4 * u[11] + part(q.y, m.eiz) + pv;
        let w = -n2 * u[4] - n4 * u[10] + part(q.z, m.eiy) + pw;
        if !self.active.get(i).copied().unwrap_or(true) {
            return (0.0, 0.0);
        }
        (v, w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beam(l: f64, hinge: [bool; 2]) -> Frame {
        Frame {
            nodes: vec![Node::free(DVec3::ZERO), Node::free(DVec3::new(l, 0.0, 0.0))],
            members: vec![Member {
                a: 0,
                b: 1,
                ea: 1e6,
                eiy: 1000.0,
                eiz: 500.0,
                gj: 300.0,
                up: DVec3::Z,
                hinge,
                rod: false,
                tension_only: false,
            }],
        }
    }

    #[test]
    fn a_pinned_column_buckles_at_eulers_load() {
        // L 4 m in 4 members, EI 1000, P 10 kN: Ncr = π²EI/L², αcr = Ncr/P
        let l = 4.0;
        let nodes: Vec<Node> = (0..=4)
            .map(|i| Node::free(DVec3::new(0.0, 0.0, l * i as f64 / 4.0)))
            .collect();
        let members: Vec<Member> = (0..4)
            .map(|i| Member {
                a: i,
                b: i + 1,
                ea: 1e7,
                eiy: 1000.0,
                eiz: 2000.0,
                gj: 300.0,
                up: DVec3::X,
                hinge: [false; 2],
                rod: false,
                tension_only: false,
            })
            .collect();
        let mut f = Frame { nodes, members };
        f.nodes[0].fix = [true, true, true, true, false, false];
        f.nodes[4].fix = [true, true, false, false, false, true];
        let case = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 4,
                f: DVec3::new(0.0, 0.0, -10.0),
                m: DVec3::ZERO,
            }],
            points: vec![],
        };
        let mut sv = f.solver();
        let s = sv.solve(&case).unwrap();
        let a = sv.alpha_cr(&s).unwrap();
        let exact = std::f64::consts::PI.powi(2) * 1000.0 / (l * l) / 10.0;
        assert!((a / exact - 1.0).abs() < 0.01, "{a} {exact}");
        // pulled: nothing buckles
        let up = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 4,
                f: DVec3::new(0.0, 0.0, 10.0),
                m: DVec3::ZERO,
            }],
            points: vec![],
        };
        let s = sv.solve(&up).unwrap();
        assert!(sv.alpha_cr(&s).is_none());
    }

    #[test]
    fn a_leaning_post_sways_by_its_chord() {
        // a cantilever post (fixed foot) holds a hinged post by a hinged
        // beam; both pressed by P: sway αcr = (3EI/H³)·H / (2P)
        let h = 3.0;
        let ei = 1000.0;
        let nodes = vec![
            Node::free(DVec3::ZERO),
            Node::free(DVec3::new(0.0, 0.0, h)),
            Node::free(DVec3::new(4.0, 0.0, 0.0)),
            Node::free(DVec3::new(4.0, 0.0, h)),
        ];
        let mk = |a, b, hinge| Member {
            a,
            b,
            ea: 1e8,
            eiy: ei,
            eiz: ei,
            gj: 1000.0,
            up: DVec3::X,
            hinge,
            rod: false,
            tension_only: false,
        };
        let mut f = Frame {
            nodes,
            members: vec![
                mk(0, 1, [false; 2]),
                mk(2, 3, [true; 2]),
                mk(1, 3, [true; 2]),
            ],
        };
        f.members[2].up = DVec3::Z;
        f.nodes[0].fix = [true; 6];
        f.nodes[2].fix = [true, true, true, true, false, false];
        f.nodes[1].fix[1] = true;
        f.nodes[3].fix[1] = true;
        f.nodes[1].fix[3] = true;
        f.nodes[1].fix[5] = true;
        let p = 1.0;
        let case = Case {
            lines: vec![],
            nodes: vec![
                NodeLoad {
                    node: 1,
                    f: DVec3::new(0.0, 0.0, -p),
                    m: DVec3::ZERO,
                },
                NodeLoad {
                    node: 3,
                    f: DVec3::new(0.0, 0.0, -p),
                    m: DVec3::ZERO,
                },
            ],
            points: vec![],
        };
        let mut sv = f.solver();
        let s = sv.solve(&case).unwrap();
        let a = sv.alpha_cr(&s).unwrap();
        // the cantilever's own P–δ lowers it a little below the chord value
        let chord = 3.0 * ei / h.powi(3) * h / (2.0 * p);
        assert!(a < chord * 1.001 && a > chord * 0.9, "{a} {chord}");
    }

    /// A force in a span, both ways: PL/4 and PL³/48EI under it at
    /// mid-span, P a b / L off it, the reactions, and the same as the
    /// member cut there with a node under the force.
    #[test]
    fn a_point_load_in_a_span_by_hand() {
        let l = 4.0;
        for hinged in [false, true] {
            let mut f = beam(l, [hinged; 2]);
            f.nodes[0].fix = [true, true, true, true, hinged, hinged];
            f.nodes[1].fix = [false, true, true, false, hinged, hinged];
            for (at, dir) in [
                (2.0, DVec3::new(0.0, 0.0, -1.0)),
                (1.0, DVec3::new(0.0, -1.0, 0.0)),
            ] {
                let case = Case {
                    points: vec![PointLoad {
                        member: 0,
                        at,
                        f: dir,
                    }],
                    ..Default::default()
                };
                let s = f.solve(&case).unwrap();
                let b = l - at;
                assert!(
                    (s.reactions[0][2] + s.reactions[0][1] - b / l).abs() < 1e-9,
                    "{:?}",
                    s.reactions[0]
                );
                assert!((s.reactions[1][2] + s.reactions[1][1] - at / l).abs() < 1e-9);
                let m = s.forces(0, at);
                let want = at * b / l;
                if dir.z != 0.0 {
                    assert!((m.my - want).abs() < 1e-9, "{m:?}");
                    let (_, w) = s.deflection(&f, 0, at);
                    let exact = -l.powi(3) / (48.0 * 1000.0);
                    assert!((w - exact).abs() < 1e-9, "{w} {exact}");
                } else {
                    assert!((m.mz.abs() - want).abs() < 1e-9, "{m:?}");
                    // P a² b² / (3 EIz L) under it
                    let (v, _) = s.deflection(&f, 0, at);
                    let exact = at * at * b * b / (3.0 * 500.0 * l);
                    assert!((v.abs() - exact).abs() < 1e-9, "{v} {exact}");
                }
                // nought at the ends, linear either side
                assert!(s.forces(0, 0.0).my.abs() < 1e-9);
                assert!(s.forces(0, l).my.abs() < 1e-9);
            }
        }
    }

    #[test]
    fn simple_span_by_hand() {
        // pinned both ends: M = qL²/8, w = 5qL⁴/(384 EI), R = qL/2
        let mut f = beam(4.0, [false; 2]);
        f.nodes[0].fix = [true, true, true, true, false, false];
        f.nodes[1].fix = [false, true, true, false, false, false];
        let case = Case {
            lines: vec![LineLoad {
                member: 0,
                q: DVec3::new(0.0, 0.0, -2.0),
            }],
            nodes: vec![],
            points: vec![],
        };
        let s = f.solve(&case).unwrap();
        assert!(
            (s.reactions[0][2] - 4.0).abs() < 1e-9,
            "{:?}",
            s.reactions[0]
        );
        assert!((s.reactions[1][2] - 4.0).abs() < 1e-9);
        let m = s.forces(0, 2.0);
        assert!((m.my - 4.0).abs() < 1e-9, "{m:?}");
        assert!(m.vz.abs() < 1e-9);
        let (_, w) = s.deflection(&f, 0, 2.0);
        let exact = -5.0 * 2.0 * 4f64.powi(4) / (384.0 * 1000.0);
        assert!((w - exact).abs() < 1e-9, "{w} {exact}");
        assert!(
            (s.disp[0][4] - 2.0 * 64.0 / (24.0 * 1000.0)).abs() < 1e-9,
            "{:?}",
            s.disp[0]
        );
    }

    #[test]
    fn cantilever_sideways_uses_iz() {
        // fixed at the start, a force F along y at the end: v = FL³/(3EIz),
        // the moment at the root F·L
        let mut f = beam(3.0, [false; 2]);
        f.nodes[0].fix = [true; 6];
        let case = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 1,
                f: DVec3::new(0.0, 1.5, 0.0),
                m: DVec3::ZERO,
            }],
            points: vec![],
        };
        let s = f.solve(&case).unwrap();
        assert!((s.disp[1][1] - 1.5 * 27.0 / (3.0 * 500.0)).abs() < 1e-9);
        assert!(
            (s.reactions[0][5] - -4.5).abs() < 1e-9,
            "{:?}",
            s.reactions[0]
        );
        assert!((s.forces(0, 0.0).mz.abs() - 4.5).abs() < 1e-9);
    }

    #[test]
    fn a_sprung_support_turns_by_its_moment() {
        // the cantilever of the test above on a rotational spring k about
        // z: the root moment F·L as before, the end moves F·L³/(3EIz) more
        // by the root's turn F·L/k times L
        let mut f = beam(3.0, [false; 2]);
        let k = 200.0;
        f.nodes[0].fix = [true, true, true, true, true, false];
        f.nodes[0].spring[2][2] = k;
        let case = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 1,
                f: DVec3::new(0.0, 1.5, 0.0),
                m: DVec3::ZERO,
            }],
            points: vec![],
        };
        let s = f.solve(&case).unwrap();
        let turn = 4.5 / k;
        assert!((s.disp[0][5] - turn).abs() < 1e-9, "{:?}", s.disp[0]);
        assert!((s.disp[1][1] - (1.5 * 27.0 / (3.0 * 500.0) + turn * 3.0)).abs() < 1e-9);
        assert!(
            (s.reactions[0][5] - -4.5).abs() < 1e-9,
            "{:?}",
            s.reactions[0]
        );
    }

    #[test]
    fn hinged_end_takes_no_moment() {
        // propped cantilever by a hinge at the end: fixed at 0, held at L
        // by a support with the member hinged there → R_B = 3qL/8
        let mut f = beam(4.0, [false, true]);
        f.nodes[0].fix = [true; 6];
        f.nodes[1].fix = [false, true, true, true, true, true];
        let case = Case {
            lines: vec![LineLoad {
                member: 0,
                q: DVec3::new(0.0, 0.0, -1.0),
            }],
            nodes: vec![],
            points: vec![],
        };
        let s = f.solve(&case).unwrap();
        assert!(
            (s.reactions[1][2] - 1.5).abs() < 1e-9,
            "{:?}",
            s.reactions[1]
        );
        assert!(s.ends[0][10].abs() < 1e-9);
        assert!((s.forces(0, 0.0).my - -2.0).abs() < 1e-9);
    }

    /// A portal braced by a cross of rods that only pull.
    fn braced(tension_only: bool) -> Frame {
        let p = |x: f64, z: f64| Node::free(DVec3::new(x, 0.0, z));
        let mut nodes = vec![p(0.0, 0.0), p(0.0, 3.0), p(4.0, 3.0), p(4.0, 0.0)];
        nodes[0].fix = [true, true, true, false, false, true];
        nodes[3].fix = [true, true, true, false, false, true];
        // the frame's own plane: held across
        nodes[1].fix[1] = true;
        nodes[2].fix[1] = true;
        let col = |a, b| Member {
            a,
            b,
            ea: 1e10,
            eiy: 100.0,
            eiz: 100.0,
            gj: 100.0,
            up: DVec3::Y,
            hinge: [true, true],
            rod: false,
            tension_only: false,
        };
        let rod = |a, b| Member {
            a,
            b,
            ea: 1e4,
            eiy: 1.0,
            eiz: 1.0,
            gj: 0.0,
            up: DVec3::Y,
            hinge: [true, true],
            rod: true,
            tension_only,
        };
        Frame {
            nodes,
            members: vec![col(0, 1), col(1, 2), col(3, 2), rod(0, 2), rod(1, 3)],
        }
    }

    #[test]
    fn rods_only_pull() {
        let push = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 1,
                f: DVec3::new(10.0, 0.0, 0.0),
                m: DVec3::ZERO,
            }],
            points: vec![],
        };
        // both rods: each takes half the shear
        let f = braced(false);
        let s = f.solve(&push).unwrap();
        let l = 5.0;
        let n3 = -s.ends[3][0];
        let n4 = -s.ends[4][0];
        assert!((n3 - 5.0 * l / 4.0).abs() < 1e-4, "{n3}");
        assert!((n4 + 5.0 * l / 4.0).abs() < 1e-4, "{n4}");
        // tension only: the pressed one drops out, the other takes all
        let f = braced(true);
        let s = f.solve(&push).unwrap();
        assert!(!s.active[4]);
        assert!((-s.ends[3][0] - 10.0 * l / 4.0).abs() < 1e-4);
        // the uplift at the foot under the stretched rod
        assert!((s.reactions[3][2] + s.reactions[0][2]).abs() < 1e-6);
        assert!((s.reactions[0][0] + s.reactions[3][0] + 10.0).abs() < 1e-6);
    }

    #[test]
    fn a_mechanism_is_named() {
        let mut f = braced(false);
        f.members.truncate(3);
        let push = Case {
            lines: vec![],
            nodes: vec![NodeLoad {
                node: 1,
                f: DVec3::new(1.0, 0.0, 0.0),
                m: DVec3::ZERO,
            }],
            points: vec![],
        };
        assert!(matches!(f.solve(&push), Err(Error::Mechanism { .. })));
    }
}
