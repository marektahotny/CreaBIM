//! A straight beam on rigid supports, loaded by point loads: its support
//! reactions (George 2026-12-06, the reactions of roof trusses).
//!
//! The method: the stiffness method for a Bernoulli–Navier beam of one
//! constant bending stiffness EI, a node at each support, end and load,
//! each node's deflection and rotation unknown, the supports holding the
//! deflection only (hinged). Two supports give the reactions of plain
//! statics (they don't depend on EI); more make it a continuous beam,
//! statically indeterminate, whose reactions follow from the beam's
//! deflection with EI the same all along. Cantilevers past the outermost
//! supports are free ends.

/// The reactions at `supports` (m along the beam, any order) of a beam
/// from `x0` to `x1` carrying `loads` (m along, the load of each case,
/// downwards positive): for each support in the order given, each case's
/// reaction (upwards positive, the load the support carries). None with
/// fewer than two supports apart.
// matrix code reads best with its indices
#[allow(clippy::needless_range_loop)]
pub fn reactions<const N: usize>(
    x0: f64,
    x1: f64,
    supports: &[f64],
    loads: &[(f64, [f64; N])],
) -> Option<Vec<[f64; N]>> {
    let snap = |x: f64| (x * 1000.0).round() / 1000.0;
    let mut xs: Vec<f64> = vec![snap(x0), snap(x1)];
    xs.extend(supports.iter().map(|x| snap(*x)));
    xs.extend(loads.iter().map(|l| snap(l.0)));
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let node = |x: f64| -> usize {
        let x = snap(x);
        xs.iter()
            .enumerate()
            .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
            .map(|p| p.0)
            .unwrap_or(0)
    };
    let held: Vec<usize> = supports.iter().map(|x| node(*x)).collect();
    let mut distinct = held.clone();
    distinct.sort();
    distinct.dedup();
    if distinct.len() < 2 {
        return None;
    }
    let n = xs.len();
    let dof = 2 * n;
    // banded: a node's two unknowns couple only with its neighbours'
    let mut k = vec![vec![0.0; dof]; dof];
    for e in 0..n - 1 {
        let l = xs[e + 1] - xs[e];
        if l <= 1e-12 {
            continue;
        }
        let (l2, l3) = (l * l, l * l * l);
        let m = [
            [12.0 / l3, 6.0 / l2, -12.0 / l3, 6.0 / l2],
            [6.0 / l2, 4.0 / l, -6.0 / l2, 2.0 / l],
            [-12.0 / l3, -6.0 / l2, 12.0 / l3, -6.0 / l2],
            [6.0 / l2, 2.0 / l, -6.0 / l2, 4.0 / l],
        ];
        let at = [2 * e, 2 * e + 1, 2 * e + 2, 2 * e + 3];
        for i in 0..4 {
            for j in 0..4 {
                k[at[i]][at[j]] += m[i][j];
            }
        }
    }
    let full = k.clone();
    let mut f = vec![[0.0; N]; dof];
    for (x, p) in loads {
        let i = 2 * node(*x);
        for c in 0..N {
            f[i][c] -= p[c];
        }
    }
    let f0 = f.clone();
    // the supports' deflections held at 0
    for &h in &distinct {
        let i = 2 * h;
        for j in 0..dof {
            k[i][j] = 0.0;
            k[j][i] = 0.0;
        }
        k[i][i] = 1.0;
        f[i] = [0.0; N];
    }
    // Gaussian elimination inside the band (symmetric positive definite)
    let band = 4;
    for p in 0..dof {
        let d = k[p][p];
        if d.abs() < 1e-14 {
            return None;
        }
        for i in p + 1..(p + band).min(dof) {
            let r = k[i][p] / d;
            if r == 0.0 {
                continue;
            }
            for j in p..(p + band).min(dof) {
                k[i][j] -= r * k[p][j];
            }
            for c in 0..N {
                f[i][c] -= r * f[p][c];
            }
        }
    }
    let mut u = vec![[0.0; N]; dof];
    for p in (0..dof).rev() {
        for c in 0..N {
            let mut s = f[p][c];
            for j in p + 1..(p + band).min(dof) {
                s -= k[p][j] * u[j][c];
            }
            u[p][c] = s / k[p][p];
        }
    }
    // each held deflection's reaction: K u − F
    let reaction = |h: usize| -> [f64; N] {
        let i = 2 * h;
        let mut r = [0.0; N];
        for c in 0..N {
            let mut s = 0.0;
            for j in i.saturating_sub(3)..(i + 4).min(dof) {
                s += full[i][j] * u[j][c];
            }
            r[c] = s - f0[i][c];
        }
        r
    };
    // two supports given at one node share its reaction
    Some(
        held.iter()
            .map(|h| {
                let same = held.iter().filter(|x| *x == h).count() as f64;
                let mut r = reaction(*h);
                for v in r.iter_mut() {
                    *v /= same;
                }
                r
            })
            .collect(),
    )
}

/// The reactions as [`reactions`], with the beam hinged over every inner
/// support: each span between two supports carries its own loads simply
/// supported, a cantilever past the outermost supports going to its
/// outer span. Statically determinate; with [`reactions`] it bounds what
/// a support may get when the beam isn't as stiff all along.
pub fn hinged<const N: usize>(
    x0: f64,
    x1: f64,
    supports: &[f64],
    loads: &[(f64, [f64; N])],
) -> Option<Vec<[f64; N]>> {
    let mut order: Vec<usize> = (0..supports.len()).collect();
    order.sort_by(|a, b| supports[*a].total_cmp(&supports[*b]));
    let mut out = vec![[0.0; N]; supports.len()];
    if order.len() < 2 {
        return None;
    }
    let last = order.len() - 2;
    for k in 0..=last {
        let (i, j) = (order[k], order[k + 1]);
        let (a, b) = (supports[i], supports[j]);
        let from = if k == 0 { x0 } else { a };
        let to = if k == last { x1 } else { b };
        let mine: Vec<(f64, [f64; N])> = loads
            .iter()
            .filter(|(x, _)| (k == 0 || *x > a) && (k == last || *x <= b))
            .copied()
            .collect();
        let r = reactions(from, to, &[a, b], &mine)?;
        for c in 0..N {
            out[i][c] += r[0][c];
            out[j][c] += r[1][c];
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6 * (1.0 + b.abs())
    }

    #[test]
    fn two_supports_give_the_statics_reactions() {
        // 10 kN at 2 m on a beam 0..6 m supported at 1 and 5 m, and 4 kN
        // on the cantilever at 6 m:
        // ΣM about 1: R5·4 = 10·1 + 4·5 → R5 = 7,5; R1 = 14 − 7,5 = 6,5
        let r = reactions(0.0, 6.0, &[1.0, 5.0], &[(2.0, [10.0]), (6.0, [4.0])]).unwrap();
        assert!(close(r[0][0], 6.5), "{r:?}");
        assert!(close(r[1][0], 7.5), "{r:?}");
    }

    #[test]
    fn a_continuous_beam_of_two_equal_spans_carries_five_eighths_inside() {
        // uniform load q on 0..2L over three supports: the middle carries
        // 10/8 qL, each end 3/8 qL (the textbook three-moment result)
        let (l, q) = (4.0, 2.0);
        let n = 400;
        let loads: Vec<(f64, [f64; 1])> = (0..n)
            .map(|i| {
                let x = (i as f64 + 0.5) * 2.0 * l / n as f64;
                (x, [q * 2.0 * l / n as f64])
            })
            .collect();
        let r = reactions(0.0, 2.0 * l, &[0.0, l, 2.0 * l], &loads).unwrap();
        assert!((r[0][0] - 3.0 / 8.0 * q * l).abs() < 0.01, "{r:?}");
        assert!((r[1][0] - 10.0 / 8.0 * q * l).abs() < 0.02, "{r:?}");
        assert!((r[2][0] - 3.0 / 8.0 * q * l).abs() < 0.01, "{r:?}");
    }

    #[test]
    fn one_support_is_no_beam() {
        assert!(reactions(0.0, 3.0, &[1.0], &[(2.0, [1.0])]).is_none());
        assert!(reactions(0.0, 3.0, &[1.0, 1.0], &[(2.0, [1.0])]).is_none());
    }

    #[test]
    fn each_case_is_solved_alone() {
        let r = reactions(0.0, 4.0, &[0.0, 4.0], &[(1.0, [4.0, 8.0])]).unwrap();
        assert!(close(r[0][0], 3.0) && close(r[1][0], 1.0));
        assert!(close(r[0][1], 6.0) && close(r[1][1], 2.0));
    }

    #[test]
    fn hinged_spans_carry_their_own_loads() {
        // 0–4–10 with 1 kN/m: spans 4 and 6, the inner support 2 + 3
        let loads: Vec<(f64, [f64; 1])> =
            (0..100).map(|k| (k as f64 * 0.1 + 0.05, [0.1])).collect();
        let r = hinged(0.0, 10.0, &[0.0, 4.0, 10.0], &loads).unwrap();
        assert!((r[0][0] - 2.0).abs() < 1e-9, "{r:?}");
        assert!((r[1][0] - 5.0).abs() < 1e-9, "{r:?}");
        assert!((r[2][0] - 3.0).abs() < 1e-9, "{r:?}");
        // two supports: the same as plain statics
        let a = hinged(0.0, 10.0, &[1.0, 9.0], &loads).unwrap();
        let b = reactions(0.0, 10.0, &[1.0, 9.0], &loads).unwrap();
        assert!((a[0][0] - b[0][0]).abs() < 1e-9 && (a[1][0] - b[1][0]).abs() < 1e-9);
    }
}
