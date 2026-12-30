//! What of the ground's cover lies on the plot (George 2026-12-30: a car
//! park drawn on another parcel was counted among the paved areas of the
//! parcel the house stands on). The plot is the parcels written in the
//! project's information, or without any the ones the building stands on;
//! their boundaries come from the project's map ([`crate::parcels`]).

use creabim_core::site::OnPlot;
use creabim_core::{ElementKind, Model};
use glam::DVec2;

use crate::openprint::area_where;

type Ring = Vec<DVec2>;

/// The parcels of the map, those of the plot and the others.
#[derive(Clone, Debug, Default)]
pub struct Plot {
    ours: Vec<(String, Ring)>,
    others: Vec<(String, Ring)>,
    /// The map has the boundary of every parcel of the plot.
    whole: bool,
}

/// What of an area counts in the plot, and what lies elsewhere.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Share {
    /// m².
    pub counted: f64,
    pub elsewhere: f64,
    /// The numbers of the parcels outside the plot it lies on.
    pub on: Vec<String>,
}

/// The parcel numbers in what is typed in the project's information
/// ("225/1, 225/2", "p. č. 199/2").
pub fn numbers(text: &str) -> Vec<String> {
    let digits = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit());
    let mut out: Vec<String> = vec![];
    for w in text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '+')) {
        let w = w.trim_matches('.');
        let mut parts = w.split('/');
        let ok = parts.next().is_some_and(digits)
            && match (parts.next(), parts.next()) {
                (None, _) => true,
                (Some(b), None) => digits(b),
                _ => false,
            };
        if ok && !out.iter().any(|n| n == w) {
            out.push(w.to_string());
        }
    }
    out
}

/// Where the building stands: its walls' middles, or its columns.
fn standing(model: &Model) -> Vec<DVec2> {
    let walls: Vec<DVec2> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) => Some((w.start + w.end) / 2.0),
            _ => None,
        })
        .collect();
    if !walls.is_empty() {
        return walls;
    }
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Column(c) => Some(c.position),
            _ => None,
        })
        .collect()
}

fn overlap(a: &[DVec2], b: &[DVec2]) -> bool {
    let span = |p: &[DVec2]| {
        p.iter()
            .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), q| {
                (lo.min(*q), hi.max(*q))
            })
    };
    let ((alo, ahi), (blo, bhi)) = (span(a), span(b));
    alo.cmple(bhi).all() && blo.cmple(ahi).all()
}

/// The area of `boundary` less `holes` that lies in any of `rings`, m².
pub fn area_in<'a>(
    boundary: &'a [DVec2],
    holes: &'a [Ring],
    rings: impl IntoIterator<Item = &'a [DVec2]>,
) -> f64 {
    let mut polys: Vec<&[DVec2]> = vec![boundary];
    polys.extend(holes.iter().map(|h| h.as_slice()));
    let n = polys.len();
    polys.extend(rings.into_iter().filter(|r| overlap(boundary, r)));
    if polys.len() == n {
        return 0.0;
    }
    area_where(&polys, |f| {
        f[0] && !f[1..n].iter().any(|x| *x) && f[n..].iter().any(|x| *x)
    })
}

impl Plot {
    pub fn of(model: &Model) -> Plot {
        let map = crate::parcels::of_model(model);
        if map.is_empty() {
            return Plot::default();
        }
        let typed = model
            .project_info()
            .map(|p| numbers(&p.1.parcels))
            .unwrap_or_default();
        Plot::new(map, &typed, &standing(model))
    }

    /// The plot out of the parcels of `map`: those `typed`, or without any
    /// those the building's points `at` lie on.
    pub fn new(map: Vec<(String, Ring)>, typed: &[String], at: &[DVec2]) -> Plot {
        let (ours, others): (Vec<_>, Vec<_>) = map.into_iter().partition(|(n, ring)| {
            if typed.is_empty() {
                at.iter().any(|p| creabim_core::polygon::contains(ring, *p))
            } else {
                typed.contains(n)
            }
        });
        let whole = !ours.is_empty() && typed.iter().all(|t| ours.iter().any(|(n, _)| n == t));
        Plot {
            ours,
            others,
            whole,
        }
    }

    /// Does the map say which parcels are the plot's?
    pub fn known(&self) -> bool {
        !self.ours.is_empty()
    }

    /// The parcels that say what lies on the plot, and whether that is
    /// what lies in them (else what lies out of them); none without a map.
    pub(crate) fn limits(&self) -> (Vec<&[DVec2]>, bool) {
        if self.whole {
            (self.ours.iter().map(|p| p.1.as_slice()).collect(), true)
        } else if self.known() {
            (self.others.iter().map(|p| p.1.as_slice()).collect(), false)
        } else {
            (vec![], false)
        }
    }

    /// The parcels of the map `boundary` lies on: number, whether of the
    /// plot, m².
    pub fn parcels_of(&self, boundary: &[DVec2], holes: &[Ring]) -> Vec<(String, bool, f64)> {
        let mine = self.ours.iter().map(|p| (p, true));
        let other = self.others.iter().map(|p| (p, false));
        mine.chain(other)
            .map(|((n, ring), ours)| {
                let a = area_in(boundary, holes, [ring.as_slice()]);
                (n.clone(), ours, a)
            })
            .filter(|p| p.2 > 0.005)
            .collect()
    }

    /// What of a paved area counts in the plot. Without a map, or a plot
    /// that is not in it, all of it but what lies on a parcel known to be
    /// another.
    pub fn share(&self, boundary: &[DVec2], holes: &[Ring], how: OnPlot) -> Share {
        let of = |p: &[DVec2]| creabim_core::polygon::signed_area2(p).abs() / 2.0;
        let all = of(boundary) - holes.iter().map(|h| of(h)).sum::<f64>();
        let counted = match how {
            OnPlot::Yes => all,
            OnPlot::No => 0.0,
            OnPlot::Auto if self.whole => {
                area_in(boundary, holes, self.ours.iter().map(|p| p.1.as_slice()))
            }
            OnPlot::Auto if self.known() => {
                all - area_in(boundary, holes, self.others.iter().map(|p| p.1.as_slice()))
            }
            OnPlot::Auto => all,
        };
        // a rounding's worth over the boundary is none
        let counted = if all - counted < 0.005 { all } else { counted };
        let elsewhere = all - counted;
        let on = if elsewhere > 0.0 && self.known() {
            self.parcels_of(boundary, holes)
                .into_iter()
                .filter(|p| !p.1)
                .map(|p| p.0)
                .collect()
        } else {
            vec![]
        };
        Share {
            counted,
            elsewhere,
            on,
        }
    }

    /// Of `boundary`, what lies in any of `rings` and counts by `how`.
    pub(crate) fn counted_in(
        &self,
        boundary: &[DVec2],
        holes: &[Ring],
        how: OnPlot,
        rings: &[Ring],
    ) -> f64 {
        let near: Vec<&[DVec2]> = rings
            .iter()
            .map(|r| r.as_slice())
            .filter(|r| overlap(boundary, r))
            .collect();
        if near.is_empty() || how == OnPlot::No {
            return 0.0;
        }
        let (parcels, inside) = match how {
            OnPlot::Auto => self.limits(),
            _ => (vec![], false),
        };
        let mut polys: Vec<&[DVec2]> = vec![boundary];
        polys.extend(holes.iter().map(|h| h.as_slice()));
        let h = polys.len();
        polys.extend(&near);
        let n = polys.len();
        polys.extend(parcels.into_iter().filter(|p| overlap(boundary, p)));
        area_where(&polys, |f| {
            f[0] && !f[1..h].iter().any(|x| *x)
                && f[h..n].iter().any(|x| *x)
                && f[n..].iter().any(|x| *x) == inside
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::polygon::rectangle;

    fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Ring {
        rectangle(DVec2::new(x0, y0), DVec2::new(x1, y1))
    }

    fn map() -> Vec<(String, Ring)> {
        vec![
            ("225/1".into(), sq(0.0, 0.0, 20.0, 30.0)),
            ("225/2".into(), sq(20.0, 0.0, 40.0, 30.0)),
            ("226".into(), sq(40.0, 0.0, 60.0, 30.0)),
        ]
    }

    #[test]
    fn numbers_are_read_as_typed() {
        assert_eq!(numbers("225/1, 225/2"), ["225/1", "225/2"]);
        assert_eq!(numbers("p. č. 199/2, k. ú. Dlhá"), ["199/2"]);
        assert_eq!(numbers("225/1 a 225/2; 226"), ["225/1", "225/2", "226"]);
        assert!(numbers("").is_empty());
    }

    /// A car park on another parcel does not count, one over the boundary
    /// counts by what lies on the plot, one over two parcels of the plot
    /// counts whole.
    #[test]
    fn paving_counts_by_the_parcel_it_lies_on() {
        let plot = Plot::new(map(), &numbers("225/1, 225/2"), &[]);
        let s = |p: Ring, how| plot.share(&p, &[], how);
        let auto = OnPlot::Auto;
        let far = s(sq(45.0, 5.0, 52.5, 10.0), auto);
        assert_eq!((far.counted, far.on), (0.0, vec!["226".to_string()]));
        assert!((far.elsewhere - 37.5).abs() < 1e-9);
        let split = s(sq(38.0, 5.0, 42.0, 10.0), auto);
        assert!((split.counted - 10.0).abs() < 1e-9 && (split.elsewhere - 10.0).abs() < 1e-9);
        let both = s(sq(18.0, 5.0, 22.0, 10.0), auto);
        assert_eq!((both.counted, both.elsewhere), (20.0, 0.0));
        // the person's own word goes over the map
        assert_eq!(s(sq(45.0, 5.0, 52.5, 10.0), OnPlot::Yes).counted, 37.5);
        assert_eq!(s(sq(5.0, 5.0, 12.5, 10.0), OnPlot::No).counted, 0.0);
        // holes are left out
        let holed = plot.share(
            &sq(38.0, 5.0, 42.0, 10.0),
            &[sq(39.0, 6.0, 41.0, 8.0)],
            auto,
        );
        assert!((holed.counted - 8.0).abs() < 1e-9);
    }

    #[test]
    fn without_typed_numbers_the_building_says_which_parcel() {
        let plot = Plot::new(map(), &[], &[DVec2::new(5.0, 5.0)]);
        assert_eq!(
            plot.share(&sq(25.0, 5.0, 30.0, 10.0), &[], OnPlot::Auto)
                .counted,
            0.0
        );
        // no map: everything counts, as before
        let none = Plot::default();
        assert_eq!(
            none.share(&sq(25.0, 5.0, 30.0, 10.0), &[], OnPlot::Auto)
                .counted,
            25.0
        );
        // a parcel of the plot missing in the map: only what is surely
        // elsewhere is left out
        let part = Plot::new(map(), &numbers("225/1, 999"), &[]);
        assert_eq!(
            part.share(&sq(70.0, 5.0, 75.0, 10.0), &[], OnPlot::Auto)
                .counted,
            25.0
        );
        assert_eq!(
            part.share(&sq(45.0, 5.0, 50.0, 10.0), &[], OnPlot::Auto)
                .counted,
            0.0
        );
    }
}
