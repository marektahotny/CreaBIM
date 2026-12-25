//! The concrete of a stair's flight where it joins its landings: the
//! waist slab runs on into the landing's slab, as it is cast and as the
//! office's sample draws it (George 2026-12-25, "SCHODISKO R1"), instead
//! of touching it at an edge.

use glam::DVec2;

/// The side profile of one flight, counter-clockwise in (along, up) from
/// its first riser: the steps on top, the sloping waist underneath.
/// `below`: the thickness of the landing it starts from (none: it stands
/// on the floor); `above`: the thickness and depth of the landing it
/// climbs to.
pub fn flight_profile(
    risers: u32,
    riser: f64,
    tread: f64,
    waist: f64,
    below: Option<f64>,
    above: Option<(f64, f64)>,
) -> Vec<DVec2> {
    let n = risers.max(1);
    if n == 1 {
        return vec![
            DVec2::ZERO,
            DVec2::new(tread, 0.0),
            DVec2::new(tread, riser),
            DVec2::new(0.0, riser),
        ];
    }
    let run = (n - 1) as f64 * tread;
    let slope = riser / tread;
    // the underside runs parallel to the line through the inner corners
    let wv = waist * (1.0 + slope * slope).sqrt();
    let soffit = |x: f64| slope * x - wv;
    let mut p = vec![DVec2::new(0.0, riser)];
    // where the soffit starts
    let from = match below {
        // down the landing's side; level with its underside until the
        // slope comes out of it
        Some(th) if wv > th => {
            p.push(DVec2::new(0.0, -th));
            (wv - th) / slope
        }
        Some(_) => 0.0,
        None => {
            p.push(DVec2::ZERO);
            wv / slope
        }
    };
    let level = match below {
        Some(th) => -th.min(wv),
        None => 0.0,
    };
    if from < run - 1e-9 {
        p.push(DVec2::new(from, level));
        let mut end = run;
        if let Some((th, depth)) = above {
            // on under the landing until it meets the landing's underside
            let under = n as f64 * riser - th;
            let meet = ((under + wv) / slope).min(run + depth);
            if meet > run + 1e-9 {
                p.push(DVec2::new(meet, soffit(meet)));
                if soffit(meet) < under - 1e-9 {
                    p.push(DVec2::new(meet, under));
                }
                p.push(DVec2::new(run, under));
                end = f64::NAN;
            }
        }
        if end.is_finite() {
            p.push(DVec2::new(run, soffit(run)));
        }
    } else {
        p.push(DVec2::new(run, level));
    }
    // back down the steps: the last riser is the edge of the floor (or
    // landing) it climbs to, so the flight stops at its top tread
    let mut steps = Vec::new();
    for i in 1..n {
        let u = i as f64 * tread;
        steps.push(DVec2::new(u, i as f64 * riser));
        if i + 1 < n {
            steps.push(DVec2::new(u, (i + 1) as f64 * riser));
        }
    }
    p.extend(steps.into_iter().rev());
    p.dedup_by(|a, b| a.distance(*b) < 1e-9);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[DVec2]) -> f64 {
        crate::polygon::signed_area2(p) / 2.0
    }

    #[test]
    fn the_waist_runs_on_into_both_landings() {
        let (n, r, t, w) = (9, 0.17333, 0.28, 0.16);
        let alone = flight_profile(n, r, t, w, None, None);
        let up = flight_profile(n, r, t, w, None, Some((r, 1.0)));
        let down = flight_profile(n, r, t, w, Some(r), None);
        // counter-clockwise, and more concrete than the bare flight
        assert!(area(&alone) > 0.0);
        assert!(area(&up) > area(&alone) + 0.01);
        assert!(area(&down) > area(&alone) + 0.01);
        // the wedge ends on the landing's underside
        let far = up
            .iter()
            .copied()
            .fold(DVec2::ZERO, |a, p| if p.x > a.x { p } else { a });
        assert!((far.y - (n as f64 * r - r)).abs() < 1e-9 && far.x > (n - 1) as f64 * t);
        // nothing hangs under the landing it starts from
        assert!(down.iter().all(|p| p.y >= -r - 1e-9));
    }
}
