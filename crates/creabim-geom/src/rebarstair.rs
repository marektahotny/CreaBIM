//! A concrete stair's reinforcement detail (George 2026-12-25, after the
//! office's sample "SCHODISKO R1", vystuz-vzory/schodisko-R1-vzor.png):
//! each flight with its landing in elevation, its bars, the distribution
//! bars seen end on with their marks' numbers, under it each bar drawn
//! out in its shape with its legs' lengths, their plan and rise; beside
//! it the sections across the flight and across the landing.

use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem};
use crate::rebardetail::{mark_lines, Detail, Pen2, BUBBLE, SUB, TEXT, TITLE};
use creabim_core::rebar::{Bar, Role, Shape};
use creabim_core::Hatch;
use creabim_services::rcstair::{Part, Rest, Strip};
use glam::DVec2;

/// What a stair's detail draws besides its bars.
#[derive(Clone, Debug, PartialEq)]
pub struct StairPart {
    pub strips: Vec<Strip>,
    pub cover: f64,
}

/// A strip's frame on paper: metres along and up to paper mm, mirrored
/// for a flight that comes back.
struct Frame {
    /// The paper point of (x0, z0).
    at: DVec2,
    x0: f64,
    z0: f64,
    /// Paper mm to a metre.
    k: f64,
    flip: f64,
}

impl Frame {
    fn p(&self, x: f64, z: f64) -> DVec2 {
        self.at + DVec2::new((x - self.x0) * self.k * self.flip, (z - self.z0) * self.k)
    }
    fn mm(&self, p: [f64; 2]) -> DVec2 {
        self.p(p[0] / 1000.0, p[1] / 1000.0)
    }
}

fn hatch(p: &mut Pen2, pts: &[DVec2], hatch: Hatch) {
    p.items.push(PlanItem::Fill {
        id: p.id,
        points: pts.to_vec(),
        hatch,
        rgb: None,
    });
}

fn shape(p: &mut Pen2, pts: &[DVec2], pen: Pen) {
    for i in 0..pts.len() {
        p.line(pts[i], pts[(i + 1) % pts.len()], pen);
    }
}

/// The concrete of a strip, the landing with its bearing, as one outline.
fn outline(st: &Strip) -> Vec<DVec2> {
    let v = DVec2::new;
    let (n, r, t) = (st.risers, st.riser, st.tread);
    let (run, wv, slope) = (st.run(), st.upright(), st.slope());
    let far = st.depth + st.bearing;
    let mut out = vec![];
    match st.part {
        Part::Upper => {
            out.push(v(-far, 0.0));
            out.push(v(-far, -st.th));
            if wv > st.th {
                out.push(v((wv - st.th) / slope, -st.th));
            } else {
                out.push(v(0.0, -st.th));
                out.push(v(0.0, -wv));
            }
        }
        _ => {
            out.push(v(0.0, 0.0));
            out.push(v(wv / slope, 0.0));
        }
    }
    if st.part == Part::Lower {
        let under = st.rise() - st.th;
        let meet = ((under + wv) / slope).clamp(run, run + st.depth);
        out.push(v(meet, slope * meet - wv));
        out.push(v(meet, under));
        out.push(v(run + far, under));
        out.push(v(run + far, st.rise()));
        out.push(v(run, st.rise()));
    } else {
        out.push(v(run, slope * run - wv));
    }
    for i in (1..n).rev() {
        out.push(v(i as f64 * t, i as f64 * r));
        out.push(v((i - 1) as f64 * t, i as f64 * r));
    }
    if st.part == Part::Upper {
        out.push(v(0.0, 0.0));
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-6);
    out
}

/// Bars of one mark once, their pieces summed.
fn once(bars: &[&Bar]) -> Vec<Bar> {
    let mut out: Vec<Bar> = vec![];
    for b in bars {
        match out.iter_mut().find(|o| o.key() == b.key()) {
            Some(o) => o.count += b.count,
            None => out.push((*b).clone()),
        }
    }
    out
}

/// A mark's text; the distribution bars by what they lie in, the ones
/// that wait in the base for the stair said so, as the sample.
fn lines_of(d: &Detail, part: &StairPart, b: &Bar) -> Vec<String> {
    let mut out = mark_lines(d, b);
    let first = part.strips.first();
    if b.role == Role::Distribution {
        let across = |w: f64| (w * 1000.0 - b.length()).abs();
        let landing = first.is_some_and(|s| !s.square && across(s.breadth) < across(s.width));
        let word = if landing { "MEDZIPODESTY" } else { "RAMENA" };
        if let Some(l) = out.last_mut() {
            *l = l.replace("SCHODISKA", word);
        }
    }
    let base = b.role == Role::Starters && b.at.is_some_and(|a| a.flight == 0 && a.at[1] < 0.0);
    if base && first.is_some_and(|s| s.part != Part::Upper) {
        out.insert(1, "OSADIŤ DO PODKLADNÉHO BETÓNU".into());
    }
    out
}

/// A cutting plane's mark across the concrete: heavy ends, its letter.
fn cut_mark(p: &mut Pen2, a: DVec2, b: DVec2, letter: &str) {
    let u = (b - a).normalize_or_zero() * 3.5;
    p.line(a - u, a, Pen::Cut);
    p.line(b, b + u, Pen::Cut);
    p.text(b + u * 1.8, letter, 3.0, Anchor::Middle);
}

fn n0(v: f64) -> String {
    format!("{v:.0}")
}

/// The drawing, its title's left at the origin.
pub(crate) fn drawing(
    p: &mut Pen2,
    d: &Detail,
    part: &StairPart,
    k: f64,
    num: &dyn Fn(&Bar) -> usize,
) {
    let title = format!("{} – {} ks", d.title(), d.pieces());
    // the flights side by side, the sections in a row under them; a
    // single flight has its section beside it
    let mut x = 0.0;
    let mut low = 0.0_f64;
    for st in &part.strips {
        p.text(DVec2::new(x, 0.0), &title, TITLE, Anchor::Start);
        p.text(
            DVec2::new(x + 0.5, -5.5),
            st.part.words(),
            SUB,
            Anchor::Start,
        );
        let (bottom, wide) = flight(p, d, part, st, k, num, DVec2::new(x, -34.0));
        low = low.min(bottom);
        x = wide + 14.0;
    }
    if part.strips.len() > 1 {
        sections(p, d, part, k, num, DVec2::new(0.0, low - 12.0), true);
    } else {
        sections(p, d, part, k, num, DVec2::new(x, 0.0), false);
    }
}

/// One flight's elevation from `corner` (its top left) down and its bars drawn out under
/// it: the lowest y and the furthest x it takes.
fn flight(
    p: &mut Pen2,
    d: &Detail,
    part: &StairPart,
    st: &Strip,
    k: f64,
    num: &dyn Fn(&Bar) -> usize,
    corner: DVec2,
) -> (f64, f64) {
    let km = k * 1000.0;
    let (run, rise) = (st.run(), st.rise());
    let far = st.depth + st.bearing;
    let thick = |r: &Rest| match r {
        Rest::On { thick, .. } => *thick,
        _ => 0.0,
    };
    // how far it all reaches along and up, m
    let bars: Vec<&Bar> = d
        .bars
        .iter()
        .filter(|b| b.at.is_some_and(|a| a.flight == st.flight))
        .collect();
    let paths: Vec<(&Bar, Vec<[f64; 2]>)> =
        bars.iter().filter_map(|b| Some((*b, b.path()?))).collect();
    let (mut lo, mut hi) = match st.part {
        Part::Lower => (0.0, run + st.depth + thick(&st.rests[1]).max(st.bearing)),
        Part::Upper => (-st.depth - thick(&st.rests[0]).max(st.bearing), run + 0.6),
        Part::Straight => (0.0, run + 0.6),
    };
    let mut z_hi = rise.max(st.top_slab().1);
    for q in paths.iter().flat_map(|(_, q)| q.iter()) {
        lo = lo.min(q[0] / 1000.0);
        hi = hi.max(q[0] / 1000.0);
        z_hi = z_hi.max(q[1] / 1000.0);
    }
    let flip = if st.part == Part::Upper { -1.0 } else { 1.0 };
    let left = corner.x + 34.0;
    let f = Frame {
        at: DVec2::new(left, corner.y),
        x0: if flip > 0.0 { lo } else { hi },
        z0: z_hi,
        k: km,
        flip,
    };
    let x_end = left + (hi - lo) * km;
    // the walls that carry it, broken off above and under
    let wall = |p: &mut Pen2, a: f64, b: f64, z0: f64, z1: f64| {
        let pts = [f.p(a, z0), f.p(b, z0 + 0.06), f.p(b, z1), f.p(a, z1 - 0.06)];
        hatch(p, &pts, Hatch::Cross);
        p.line(pts[1], pts[2], Pen::Projection);
        p.line(pts[3], pts[0], Pen::Projection);
        p.line(pts[0], pts[1], Pen::Fine);
        p.line(pts[2], pts[3], Pen::Fine);
    };
    let mut z_lo: f64 = if st.part == Part::Upper { -st.th } else { -0.2 };
    if st.part != Part::Straight {
        let i = if st.part == Part::Lower { 1 } else { 0 };
        let t = thick(&st.rests[i]).max(st.bearing);
        let (zt, near, s) = if st.part == Part::Lower {
            (rise, run + st.depth, 1.0)
        } else {
            (0.0, -st.depth, -1.0)
        };
        let out = near + s * t;
        let (under, over) = (zt - st.th - 0.45, zt + 0.35);
        if t > st.bearing + 1e-6 {
            // one wall round the landing's end
            let deep = near + s * st.bearing;
            let pts: Vec<DVec2> = [
                (near, under),
                (near, zt - st.th),
                (deep, zt - st.th),
                (deep, zt),
                (near, zt),
                (near, over - 0.06),
                (out, over),
                (out, under + 0.06),
            ]
            .iter()
            .map(|q| f.p(q.0, q.1))
            .collect();
            hatch(p, &pts, Hatch::Cross);
            for (i, j, pen) in [
                (0, 1, Pen::Projection),
                (4, 5, Pen::Projection),
                (5, 6, Pen::Fine),
                (6, 7, Pen::Projection),
                (7, 0, Pen::Fine),
            ] {
                p.line(pts[i], pts[j], pen);
            }
        } else {
            wall(p, near, out, zt, over);
            wall(p, near, out, under, zt - st.th);
        }
        z_lo = z_lo.min(zt - st.th - 0.45);
    }
    // the floor at the top and what carries it
    if st.part != Part::Lower {
        let (zb, zt) = st.top_slab();
        let end = hi.max(run + 0.6);
        let pts = [f.p(run, zb), f.p(end, zb), f.p(end, zt), f.p(run, zt)];
        p.line(pts[0], pts[1], Pen::Projection);
        p.line(pts[2], pts[3], Pen::Projection);
        p.line(pts[3], pts[0], Pen::Projection);
        p.line(pts[1], pts[2], Pen::Fine);
        if let Rest::On { thick, .. } = &st.rests[1] {
            wall(p, st.face, st.face + thick, zb - 0.45, zb);
        }
    }
    // the slab under the foot
    if st.part != Part::Upper {
        p.line(f.p(lo - 0.1, 0.0), f.p(0.0, 0.0), Pen::Projection);
        let foot = st.upright() / st.slope();
        p.line(
            f.p(foot, 0.0),
            f.p(run.min(foot + 1.2), 0.0),
            Pen::Projection,
        );
        p.line(
            f.p(lo - 0.1, -0.2),
            f.p(run.min(foot + 1.2), -0.2),
            Pen::Fine,
        );
    }
    let conc: Vec<DVec2> = outline(st).iter().map(|q| f.p(q.x, q.y)).collect();
    shape(p, &conc, Pen::Cut);
    // the bars, and the others seen end on with their numbers
    for (_, q) in &paths {
        p.bar(q.iter().map(|q| f.mm(*q)).collect());
    }
    let mut ends: Vec<(f64, usize, Vec<[f64; 2]>)> = bars
        .iter()
        .filter(|b| !b.dots().is_empty())
        .map(|b| (b.phi, num(b), b.dots()))
        .collect();
    if st.part == Part::Upper {
        // the landing's bars, listed with the lower flight's
        if let Some(low) = part.strips.iter().find(|x| x.part == Part::Lower) {
            let (r0, z0) = (low.run() * 1000.0, low.rise() * 1000.0);
            for b in d
                .bars
                .iter()
                .filter(|b| b.at.is_some_and(|a| a.flight == low.flight))
            {
                let q: Vec<[f64; 2]> = b
                    .dots()
                    .iter()
                    .filter(|q| q[0] > r0 + 30.0 && q[1] > z0 - st.th * 1000.0)
                    .map(|q| [r0 - q[0], q[1] - z0])
                    .collect();
                if q.len() == b.count && !st.square {
                    ends.push((b.phi, num(b), q));
                }
            }
        }
    }
    let mut said: Vec<DVec2> = vec![];
    for (phi, number, q) in &ends {
        let r = (phi / 2.0 * k).max(0.45);
        for q in q {
            p.dot(f.mm(*q), r);
            // its number outside the concrete, on the side it is nearer to
            let (x, z) = (q[0] / 1000.0, q[1] / 1000.0);
            let (mid, tilt) = if x < 0.0 {
                (-st.th / 2.0, 0.0)
            } else if x > run && st.part == Part::Lower {
                (rise - st.th / 2.0, 0.0)
            } else {
                (st.slope() * x - st.upright() / 2.0, st.angle())
            };
            let up = z > mid;
            // over the flight past the steps
            let (dx, dz) = match (up, tilt > 0.0) {
                (true, true) => (-0.03, st.riser * 0.9 + 0.07),
                (true, false) => (0.0, 0.09),
                (false, true) => (0.06, -0.1),
                (false, false) => (0.0, -0.1),
            };
            // clear of the numbers already there
            let mut to = f.p(x + dx, z + dz);
            let step = DVec2::new(0.0, if up { 2.4 } else { -2.4 });
            while said
                .iter()
                .any(|q| (q.x - to.x).abs() < 2.6 && (q.y - to.y).abs() < 2.2)
            {
                to += step;
            }
            said.push(to);
            p.text(to, &number.to_string(), 2.0, Anchor::Middle);
        }
    }
    // their spacing, between two of them: along the flight, in the landing
    for flat in [false, true] {
        let row = bars
            .iter()
            .filter(|b| b.role == Role::Distribution && b.spacing.is_some())
            .map(|b| (b.spacing.unwrap_or(0.0), b.dots()))
            .filter(|(_, q)| q.len() > 2 && ((q[1][1] - q[0][1]).abs() < 1.0) == flat)
            .max_by_key(|(_, q)| q.len());
        if let Some((s, q)) = row {
            let i = q.len() / 3;
            let (a, b) = (f.mm(q[i]), f.mm(q[i + 1]));
            let (a, b) = if a.x < b.x { (a, b) } else { (b, a) };
            let down = -(b - a).perp().normalize_or_zero() * (st.waist * km + 5.0);
            p.dim_text(a + down, b + down, 0.0, format!("á {}", n0(s)));
        }
    }
    // where the sections cut
    let x = st.tread * 1.5;
    let (lo_z, hi_z) = (st.slope() * x - st.upright(), 2.0 * st.riser);
    let first = part.strips.first().is_some_and(|q| q.flight == st.flight);
    if first {
        cut_mark(p, f.p(x, hi_z + 0.12), f.p(x, lo_z - 0.22), "A");
        if st.part == Part::Lower {
            let x = run + st.depth * 0.8;
            cut_mark(p, f.p(x, rise + 0.2), f.p(x, rise - st.th - 0.2), "B");
        }
    }
    // the dimensions: over it the treads and the landing, at its side the
    // risers, the slabs' thicknesses, under it the span
    let up = z_hi + 0.42;
    let chain = |p: &mut Pen2, xs: &[(f64, String)], z: f64| {
        for w in xs.windows(2) {
            let (a, b) = (f.p(w[0].0, z), f.p(w[1].0, z));
            let (a, b) = if a.x < b.x { (a, b) } else { (b, a) };
            p.dim_text(a, b, 0.0, w[1].1.clone());
        }
    };
    let mm = |v: f64| n0(v * 1000.0);
    let treads = format!("{}x{}={}", st.risers - 1, mm(st.tread), mm(run));
    let (a, b) = st.faces();
    match st.part {
        Part::Lower => {
            chain(
                p,
                &[
                    (0.0, String::new()),
                    (run, treads),
                    (run + st.depth, mm(st.depth)),
                    (run + far, mm(st.bearing)),
                ],
                up,
            );
        }
        Part::Upper => {
            chain(
                p,
                &[
                    (-far, String::new()),
                    (-st.depth, mm(st.bearing)),
                    (0.0, mm(st.depth)),
                    (run, treads),
                ],
                up,
            );
        }
        Part::Straight => chain(p, &[(0.0, String::new()), (run, treads)], up),
    }
    let low = z_lo - 0.25;
    let start = if st.part == Part::Upper { a } else { 0.0 };
    let mut xs = vec![(start, String::new())];
    if a > start + 1e-6 {
        xs.push((a, mm(a - start)));
    }
    xs.push((b, format!("ln = {}", mm(b - a))));
    chain(p, &xs, low);
    // the risers, beside the foot of the flight
    let side = if flip > 0.0 {
        left - 10.0
    } else {
        x_end + 26.0
    };
    let (za, zb) = (f.p(0.0, 0.0).y, f.p(0.0, rise).y);
    p.dim_text(
        DVec2::new(side, zb),
        DVec2::new(side, za),
        0.0,
        format!(
            "{}x{}={}",
            st.risers,
            format!("{:.2}", st.riser * 1000.0).replace('.', ","),
            mm(rise)
        ),
    );
    // the waist square to its slope, in the middle of the flight
    let x = run * 0.5;
    let foot = DVec2::new(x, st.slope() * x);
    let nrm = DVec2::new(st.angle().sin(), -st.angle().cos()) * st.waist;
    p.dim_text(
        f.p(foot.x, foot.y),
        f.p(foot.x + nrm.x, foot.y + nrm.y),
        0.0,
        mm(st.waist),
    );
    // the levels
    let land = match st.part {
        Part::Lower => Some((run + far, rise)),
        Part::Upper => Some((-far, 0.0)),
        Part::Straight => None,
    };
    if let Some((x, z)) = land {
        let at = f.p(x, z);
        let t = thick(&st.rests[if st.part == Part::Lower { 1 } else { 0 }]);
        let past = ((t - st.bearing).max(0.0)) * km;
        p.level(at + DVec2::new(past + 2.0, 0.0), 12.0, st.z + z, true);
        p.dim(
            DVec2::new(at.x + past + 4.0, at.y - st.th * km),
            DVec2::new(at.x + past + 4.0, at.y),
            0.0,
            st.th * 1000.0,
        );
    }
    match st.part {
        Part::Upper => {
            let z = st.top_slab().1;
            let q = f.p(hi, z);
            p.level(DVec2::new(q.x - 16.0, q.y), 14.0, st.z + z, true);
        }
        _ => {
            let q = f.p(lo, 0.0);
            p.level(DVec2::new(q.x - 34.0, q.y), 12.0, st.z, true);
            if st.part == Part::Straight {
                let z = st.top_slab().1;
                p.level(f.p(hi, z), 14.0, st.z + z, true);
            }
        }
    }
    // each bar drawn out in its shape, under where it lies
    let mut y = f.p(0.0, low).y - 10.0;
    let mut wide = x_end + 30.0;
    let shapes: Vec<&Bar> = paths.iter().map(|(b, _)| *b).collect();
    for b in once(&shapes) {
        let Some(q) = b.path() else { continue };
        let pts: Vec<DVec2> = q.iter().map(|q| f.mm(*q)).collect();
        let (bottom, right) = bent(p, &lines_of(d, part, &b), &b, &pts, y, num(&b));
        y = bottom - 5.0;
        wide = wide.max(right);
    }
    (y, wide)
}

/// A bent bar drawn out with its highest point at `y`: its legs'
/// lengths, a sloping leg's plan and rise, its mark. The lowest y and
/// the furthest x.
fn bent(
    p: &mut Pen2,
    lines: &[String],
    b: &Bar,
    at: &[DVec2],
    y: f64,
    number: usize,
) -> (f64, f64) {
    let high = at.iter().map(|q| q.y).fold(f64::MIN, f64::max);
    let pts: Vec<DVec2> = at.iter().map(|q| *q + DVec2::new(0.0, y - high)).collect();
    p.bar(pts.clone());
    let legs: Vec<f64> = match b.shape {
        Shape::Bent { legs, .. } => legs.iter().copied().filter(|l| *l > 0.0).collect(),
        Shape::Angle { a, b } => vec![a, b],
        _ => vec![],
    };
    // a hook square to a sloping leg takes the room under it: its plan
    // and rise are then over it
    let skew = |i: usize| {
        let v = pts[i + 1] - pts[i];
        v.x.abs() > 0.3 && v.y.abs() > 0.3
    };
    let hooked = legs.iter().enumerate().any(|(i, l)| *l <= 200.0 && skew(i));
    let last = legs.len().saturating_sub(1);
    let mut low = pts.iter().map(|q| q.y).fold(f64::MAX, f64::min);
    let mut right = pts.iter().map(|q| q.x).fold(f64::MIN, f64::max);
    for (i, (w, l)) in pts.windows(2).zip(&legs).enumerate() {
        let (a, c) = if w[0].x <= w[1].x {
            (w[0], w[1])
        } else {
            (w[1], w[0])
        };
        let v = c - a;
        let mid = (a + c) / 2.0;
        if v.x.abs() < 0.3 {
            // upright: its length beside it, on the outer side
            let mean = pts.iter().map(|q| q.x).sum::<f64>() / pts.len() as f64;
            let s = if mid.x < mean { -2.4 } else { 2.4 };
            p.vtext(mid + DVec2::new(s, 0.0), &n0(*l), TEXT);
        } else if v.y.abs() < 0.3 {
            p.text(mid + DVec2::new(0.0, 2.3), &n0(*l), TEXT, Anchor::Middle);
        } else {
            let ang = v.y.atan2(v.x);
            let over = DVec2::from_angle(ang).perp() * 2.3;
            if *l > 200.0 {
                p.atext(mid + over, ang, &n0(*l), TEXT);
                // its plan and rise, dashed under it
                let (q0, q1) = if a.y < c.y { (a, c) } else { (c, a) };
                let corner = if hooked {
                    DVec2::new(q0.x, q1.y)
                } else {
                    DVec2::new(q1.x, q0.y)
                };
                let (far, near) = if hooked { (q0, q1) } else { (q1, q0) };
                p.line(q0, corner, Pen::Hidden);
                p.line(corner, q1, Pen::Hidden);
                let real = (v.y / v.x).abs().atan();
                p.text(
                    (near + corner) / 2.0 + DVec2::new(0.0, if hooked { 2.3 } else { -2.2 }),
                    &n0((l * real.cos() / 5.0).round() * 5.0),
                    TEXT,
                    Anchor::Middle,
                );
                let s = if far.x > near.x { 2.4 } else { -2.4 };
                p.vtext(
                    (corner + far) / 2.0 + DVec2::new(s, 0.0),
                    &n0((l * real.sin() / 5.0).round() * 5.0),
                    TEXT,
                );
                if *l > 1000.0 && !hooked {
                    // its slope, inside the corner
                    p.text(
                        q0 + DVec2::new((corner.x - q0.x).signum() * 14.0, 2.6),
                        &format!("{}°", n0(real.to_degrees())),
                        TEXT,
                        Anchor::Middle,
                    );
                }
                low = low.min(q0.y - 4.0);
            } else {
                // past its free end
                let (end, from) = if i == last {
                    (w[1], w[0])
                } else {
                    (w[0], w[1])
                };
                let to = end + (end - from).normalize_or_zero() * 3.0;
                p.text(to, &n0(*l), TEXT, Anchor::Middle);
                low = low.min(to.y - 2.0);
            }
        }
    }
    right += 5.0;
    let used = p.mark(DVec2::new(right + BUBBLE, y - BUBBLE - 1.0), number, lines);
    let text = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
    (
        low.min(y - used - 2.0),
        right + 2.0 * BUBBLE + 1.0 + text * TEXT * 0.62,
    )
}

/// The sections across a flight and across the landing, from `x` on, the
/// distribution bars drawn out under each.
fn sections(
    p: &mut Pen2,
    d: &Detail,
    part: &StairPart,
    k: f64,
    num: &dyn Fn(&Bar) -> usize,
    at: DVec2,
    row: bool,
) {
    let km = k * 1000.0;
    let (mut x, mut y) = (at.x, at.y);
    let along = |st: &Strip, role: Role| -> Vec<&Bar> {
        d.bars
            .iter()
            .filter(|b| b.role == role && b.at.is_some_and(|a| a.flight == st.flight))
            .filter(|b| b.path().is_some())
            .collect()
    };
    // a row of bars across `w` m from `x0`, `z` paper mm high, numbered
    let dots = |p: &mut Pen2, b: &Bar, x0: f64, w: f64, z: f64, over: bool| -> Vec<f64> {
        let s = b.spacing.unwrap_or(0.0) * k;
        let n = b.count;
        let from = x0 + (w * km - s * (n.max(1) - 1) as f64) / 2.0;
        let r = (b.phi / 2.0 * k).max(0.45);
        (0..n)
            .map(|i| {
                let c = DVec2::new(from + i as f64 * s, z);
                p.dot(c, r);
                let dy = if over { 3.4 } else { -3.4 };
                p.text(
                    c + DVec2::new(0.0, dy),
                    &num(b).to_string(),
                    2.0,
                    Anchor::Middle,
                );
                c.x
            })
            .collect()
    };
    let spread = |p: &mut Pen2, xs: &[f64], y: f64, s: f64| {
        if xs.len() > 2 {
            let i = xs.len() / 2;
            p.dim_text(DVec2::new(xs[i - 1], y), DVec2::new(xs[i], y), 0.0, n0(s));
        }
    };
    let first_flight = part.strips.first().map_or(0, |s| s.flight);
    let dist = |st: &Strip, len: f64| -> Vec<&Bar> {
        d.bars
            .iter()
            .filter(|b| match b.at {
                Some(a) => {
                    b.role == Role::Distribution
                        && (b.length() / 1000.0 - len).abs() < 0.35
                        && (a.flight == st.flight || part.strips.len() > 1)
                }
                // one added by hand, lying nowhere in the elevations
                None => st.flight == first_flight && (len - st.width).abs() < 1e-9,
            })
            .collect()
    };
    let Some(first) = part.strips.first() else {
        return;
    };
    let cover = part.cover * k;
    // A-A, a flight
    let st = first;
    p.text(DVec2::new(x, y), "REZ A-A", TITLE, Anchor::Start);
    p.text(
        DVec2::new(x + 0.5, y - 5.5),
        "REZ RAMENOM",
        SUB,
        Anchor::Start,
    );
    y -= 16.0;
    let (w, h) = (st.width * km, st.waist * km);
    p.rect(DVec2::new(x, y - h), DVec2::new(x + w, y), Pen::Cut);
    // the longest of its bottom bars: the flight's main ones
    let main = along(st, Role::Bottom)
        .into_iter()
        .max_by(|a, b| a.length().total_cmp(&b.length()));
    let mut gone = y - h;
    if let Some(b) = main {
        let z = y - h + cover + b.phi / 2.0 * k;
        let xs = dots(p, b, x, st.width, z, false);
        let z = z + (b.phi / 2.0 + 5.0) * k;
        p.bar(vec![DVec2::new(x + cover, z), DVec2::new(x + w - cover, z)]);
        spread(p, &xs, y - h - 9.0, b.spacing.unwrap_or(0.0));
        gone -= 9.0;
    }
    p.dim(
        DVec2::new(x, gone - 7.0),
        DVec2::new(x + w, gone - 7.0),
        0.0,
        st.width * 1000.0,
    );
    p.dim(
        DVec2::new(x + w + 6.0, y - h),
        DVec2::new(x + w + 6.0, y),
        0.0,
        st.waist * 1000.0,
    );
    y = gone - 17.0;
    let straight = |p: &mut Pen2, bars: &[&Bar], x: f64, y: &mut f64| {
        for b in once(bars) {
            let l = b.length() * k;
            let from = x + part.cover * k;
            p.bar(vec![DVec2::new(from, *y), DVec2::new(from + l, *y)]);
            p.text(
                DVec2::new(from + l / 2.0, *y + 2.3),
                &n0(b.length()),
                TEXT,
                Anchor::Middle,
            );
            let used = p.mark(
                DVec2::new(x + BUBBLE, *y - 4.0 - BUBBLE),
                num(&b),
                &lines_of(d, part, &b),
            );
            *y -= 6.0 + used + 8.0;
        }
    };
    straight(p, &dist(st, st.width), x, &mut y);
    // B-B, the landing across both flights
    let Some(st) = part.strips.iter().find(|s| s.part == Part::Lower) else {
        return;
    };
    if row {
        (x, y) = (x + st.width * km + 90.0, at.y);
    } else {
        y -= 6.0;
    }
    p.text(DVec2::new(x, y), "REZ B-B", TITLE, Anchor::Start);
    p.text(
        DVec2::new(x + 0.5, y - 5.5),
        "REZ MEDZIPODESTOU",
        SUB,
        Anchor::Start,
    );
    y -= 18.0;
    let (w, h) = (st.breadth * km, st.th * km);
    p.rect(DVec2::new(x, y - h), DVec2::new(x + w, y), Pen::Cut);
    let mut ds: Vec<f64> = vec![];
    for s in &part.strips {
        if st.square && s.part == Part::Upper {
            continue;
        }
        let x0 = if s.part == Part::Lower {
            x
        } else {
            x + w - s.width * km
        };
        // what runs through the landing's middle, under and on top
        let at = match s.part {
            Part::Lower => (s.run() + s.depth * 0.8) * 1000.0,
            _ => -s.depth * 800.0,
        };
        let top = if s.part == Part::Lower { s.rise() } else { 0.0 };
        let mut over = false;
        let mut under = false;
        for b in d
            .bars
            .iter()
            .filter(|b| b.at.is_some_and(|a| a.flight == s.flight))
        {
            let Some(q) = b.path() else { continue };
            let hit = q.windows(2).find_map(|w| {
                let (lo, hi) = if w[0][0] < w[1][0] {
                    (w[0], w[1])
                } else {
                    (w[1], w[0])
                };
                (hi[0] - lo[0] > 1.0 && at >= lo[0] && at <= hi[0]).then(|| lo[1])
            });
            let Some(z) = hit else { continue };
            let up = z > (top - s.th / 2.0) * 1000.0;
            if (up && over) || (!up && under) {
                continue;
            }
            let zz = y - (top * 1000.0 - z) * k;
            let xs = dots(p, b, x0, s.width, zz, up);
            if up {
                over = true;
            } else {
                under = true;
                if ds.is_empty() {
                    ds = xs;
                    spread(p, &ds, y - h - 9.0, b.spacing.unwrap_or(0.0));
                }
            }
        }
    }
    if !st.square {
        // the distribution bars lie inside of them
        for z in [y - h + cover + 14.0 * k, y - cover - 14.0 * k] {
            p.bar(vec![DVec2::new(x + cover, z), DVec2::new(x + w - cover, z)]);
        }
    }
    p.dim(
        DVec2::new(x, y - h - 16.0),
        DVec2::new(x + w, y - h - 16.0),
        0.0,
        st.breadth * 1000.0,
    );
    p.dim(
        DVec2::new(x + w + 6.0, y - h),
        DVec2::new(x + w + 6.0, y),
        0.0,
        st.th * 1000.0,
    );
    y -= h + 26.0;
    if !st.square {
        straight(p, &dist(st, st.breadth), x, &mut y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(part: Part) -> Strip {
        Strip {
            flight: 0,
            part,
            risers: 9,
            riser: 0.17,
            tread: 0.28,
            width: 1.0,
            waist: 0.16,
            th: 0.17,
            depth: 1.0,
            breadth: 2.2,
            square: false,
            bearing: 0.15,
            z: 0.0,
            floor: None,
            rests: [Rest::Ground, Rest::Ground],
            face: 2.24,
        }
    }

    /// The landing's top is level and its end square, up to the riser.
    #[test]
    fn a_landing_is_level_in_the_elevation() {
        let has =
            |o: &[DVec2], x: f64, y: f64| o.iter().any(|q| q.distance(DVec2::new(x, y)) < 1e-6);
        let up = outline(&strip(Part::Upper));
        assert!(has(&up, 0.0, 0.0) && has(&up, -1.15, 0.0) && has(&up, -1.15, -0.17));
        let low = outline(&strip(Part::Lower));
        let z = 9.0 * 0.17;
        assert!(has(&low, 2.24, z) && has(&low, 3.39, z) && has(&low, 3.39, z - 0.17));
    }
}
