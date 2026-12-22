//! Niches (nika, výklenok): a recess cut into one face of a wall, the wall
//! thinner there (George 2026-12-02). A niche is an [`Opening`] of kind
//! [`crate::OpeningKind::Niche`]: as wide, high and set as high as any
//! opening, [`Opening::niche_depth`] deep from the face it opens to.
//!
//! A door or window set into a niche stands in what is left of the wall:
//! [`host_in_niche`] gives the wall (and its build-up) as thin as the
//! niches round it leave it, so its frame, sills and reveals are drawn and
//! built there.

use crate::assembly::Assembly;
use crate::{ElementKind, Model, Opening, Wall};
use glam::DVec2;

/// The niches in `o`'s wall that hold it, each as `(from, to)` across the
/// wall (its left positive): those along the whole of its width and
/// beside it up the wall.
pub fn niches_round(model: &Model, o: &Opening, wall: &Wall) -> Vec<(f64, f64)> {
    if o.is_niche() {
        return vec![];
    }
    let (u0, u1) = (o.offset, o.offset + o.width);
    let (v0, v1) = (o.sill, o.sill + o.height);
    model
        .dependents(o.host)
        .into_iter()
        .filter_map(|d| match &model.get(d)?.kind {
            ElementKind::Opening(n) if n.is_niche() => {
                let (a, b) = (n.offset, n.offset + n.width);
                let (c, e) = (n.sill, n.sill + n.height);
                (a <= u0 + 1e-6 && b >= u1 - 1e-6 && c < v1 - 1e-6 && e > v0 + 1e-6)
                    .then(|| n.niche_span(wall))
                    .flatten()
            }
            _ => None,
        })
        .collect()
}

/// What is left of a wall across it, `(from, to)`, where `niches` take
/// their depth from its faces.
pub fn left_between(wall: &Wall, niches: &[(f64, f64)]) -> (f64, f64) {
    let t = wall.thickness / 2.0;
    let (mut a, mut b) = (-t, t);
    for &(n0, n1) in niches {
        if (n0 + n1) / 2.0 > 0.0 {
            b = b.min(n0);
        } else {
            a = a.max(n1);
        }
    }
    if b - a < 0.01 {
        let m = (a + b) / 2.0;
        (m - 0.005, m + 0.005)
    } else {
        (a, b)
    }
}

/// Wall `wall` (built up as `asm`) as it is where `o` stands: thinner
/// where `o` is set into a niche, its centre line moved to the middle of
/// what is left and its build-up cut to the layers left there. None
/// where `o` is in no niche (or the wall is curved).
pub fn host_in_niche(
    model: &Model,
    o: &Opening,
    wall: &Wall,
    asm: Option<&Assembly>,
) -> Option<(Wall, Option<Assembly>, f64)> {
    if wall.is_arc() {
        return None;
    }
    let niches = niches_round(model, o, wall);
    if niches.is_empty() {
        return None;
    }
    Some(reduced(wall, asm, left_between(wall, &niches)))
}

/// `wall` (and `asm`) cut down to the band `(a, b)` across it: the wall,
/// its build-up and how far its centre line moved to its left.
pub fn reduced(
    wall: &Wall,
    asm: Option<&Assembly>,
    (a, b): (f64, f64),
) -> (Wall, Option<Assembly>, f64) {
    let shift = (a + b) / 2.0;
    let d = wall.direction();
    let n = DVec2::new(-d.y, d.x);
    let mut w = wall.clone();
    w.start += n * shift;
    w.end += n * shift;
    w.thickness = b - a;
    let asm = asm.map(|x| {
        let mut x = x.clone();
        let bands = crate::assembly::wall_bands(&x, wall);
        let mut layers = vec![];
        for (l, band) in x.layers.iter().zip(&bands) {
            let over = band.s1.min(b) - band.s0.max(a);
            if over > 1e-6 {
                let mut l = l.clone();
                l.thickness = over;
                layers.push(l);
            }
        }
        x.layers = layers;
        x
    });
    (w, asm, shift)
}

/// Walls whose end butts into a wall's face where a niche is cut run on
/// into the niche to its back (George 2026-12-02: a niche must join the
/// walls meeting it): both faces of the end on the niche's opening, the
/// wall heading into it.
pub fn run_into_niches(
    model: &Model,
    joins: &mut std::collections::HashMap<crate::ElementId, crate::WallEnds>,
) {
    // each niche: its wall, from and to along it, its face and back
    // across it
    let mut niches: Vec<(&Wall, f64, f64, f64, f64)> = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let Some(ElementKind::Wall(h)) = model.get(o.host).map(|x| &x.kind) else {
            continue;
        };
        if h.is_arc() {
            continue;
        }
        let Some((s0, s1)) = o.niche_span(h) else {
            continue;
        };
        let t = h.thickness / 2.0;
        let (face, back) = if s1 >= t - 1e-9 { (s1, s0) } else { (s0, s1) };
        niches.push((h, o.offset, o.offset + o.width, face, back));
    }
    if niches.is_empty() {
        return;
    }
    for e in model.iter() {
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.is_arc() || w.curtain.is_some() {
            continue;
        }
        let Some(ends) = joins.get_mut(&e.id) else {
            continue;
        };
        let d = w.direction();
        let n = DVec2::new(-d.y, d.x);
        let t = w.thickness / 2.0;
        for at_end in [false, true] {
            let i = usize::from(at_end);
            let (ul, ur) = if at_end {
                (ends.end_u(w, 1.0), ends.end_u(w, -1.0))
            } else {
                (ends.start_u(1.0), ends.start_u(-1.0))
            };
            let pl = w.start + d * ul + n * t;
            let pr = w.start + d * ur - n * t;
            let out = if at_end { d } else { -d };
            for &(h, u0, u1, face, back) in &niches {
                if std::ptr::eq(h, w) || h.level != w.level {
                    continue;
                }
                let hd = h.direction();
                let hn = DVec2::new(-hd.y, hd.x);
                let on = |p: DVec2| {
                    let q = p - h.start;
                    let u = q.dot(hd);
                    (q.dot(hn) - face).abs() < 0.01 && u > u0 - 1e-3 && u < u1 + 1e-3
                };
                // into the wall: from its face towards its back
                let inward = hn * (back - face).signum();
                let k = out.dot(inward);
                if k < 0.3 || !on(pl) || !on(pr) {
                    continue;
                }
                let run = (face - back).abs() / k;
                if at_end {
                    ends.end[0] += run;
                    ends.end[1] += run;
                } else {
                    ends.start[0] += run;
                    ends.start[1] += run;
                }
                // its core with its faces, into the niche's back
                ends.core[i] = 0.0;
                ends.core_line[i] = None;
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Element, ElementId, OpeningKind};

    fn wall_on(level: ElementId) -> Wall {
        Wall::new(level, DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0), 0.5, 3.0)
    }

    fn wall() -> Wall {
        wall_on(ElementId::new())
    }

    fn opening(
        host: ElementId,
        kind: OpeningKind,
        offset: f64,
        sill: f64,
        w: f64,
        h: f64,
    ) -> Opening {
        Opening {
            niche_depth: None,
            head: None,
            garage: None,
            host,
            kind,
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
    fn a_niche_opens_to_the_interior_unless_flipped() {
        let w = wall();
        let mut n = opening(ElementId::new(), OpeningKind::Niche, 1.0, 0.0, 1.0, 2.0);
        n.niche_depth = Some(0.2);
        // the interior is the wall's left unless it is flipped
        let near = |x: Option<(f64, f64)>, a: f64, b: f64| {
            x.is_some_and(|(p, q)| (p - a).abs() < 1e-9 && (q - b).abs() < 1e-9)
        };
        assert!(near(n.niche_span(&w), 0.05, 0.25));
        n.flip_facing = true;
        assert!(near(n.niche_span(&w), -0.25, -0.05));
        // never through the wall
        n.niche_depth = Some(2.0);
        let (a, b) = n.niche_span(&w).unwrap();
        assert!((b - a - 0.49).abs() < 1e-9);
    }

    #[test]
    fn a_window_in_a_niche_stands_in_what_is_left_of_the_wall() {
        let mut m = Model::default();
        let lv = Element::new(
            "L",
            ElementKind::Level(crate::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let we = Element::new("W", ElementKind::Wall(wall_on(lv.id)));
        let wid = we.id;
        let mut n = opening(wid, OpeningKind::Niche, 1.0, 0.5, 1.6, 1.8);
        n.niche_depth = Some(0.2);
        let ne = Element::new("Niche", ElementKind::Opening(n));
        let win = opening(wid, OpeningKind::Window, 1.2, 0.9, 1.2, 1.2);
        let away = opening(wid, OpeningKind::Window, 4.0, 0.9, 1.2, 1.2);
        crate::Transaction::new("t")
            .insert(lv)
            .insert(we)
            .insert(ne)
            .apply(&mut m)
            .unwrap();
        let ElementKind::Wall(w) = &m.get(wid).unwrap().kind else {
            unreachable!()
        };
        let (r, _, shift) = host_in_niche(&m, &win, w, None).expect("in the niche");
        assert!((r.thickness - 0.3).abs() < 1e-9);
        assert!((shift + 0.1).abs() < 1e-9);
        assert!((r.start.y + 0.1).abs() < 1e-9);
        assert!(host_in_niche(&m, &away, w, None).is_none());
    }
}
