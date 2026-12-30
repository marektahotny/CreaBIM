//! The buildings that stand there already, in the site plan (George
//! 2026-12-30): outlined ([`SiteForm::Building`]) or modelled as a mass
//! ([`creabim_core::FreeMesh::existing`]). Those on the plot count in its
//! built-up area ([`crate::summary`]) and are outlined heavy; a
//! neighbour's are hatched lightly and count nowhere.

use creabim_core::polygon::contains;
use creabim_core::site::{Existing, SiteForm};
use creabim_core::{Element, ElementId, ElementKind, FreeMesh, Model};
use glam::{DVec2, DVec3};

use crate::plan::{Pen, PlanItem};

/// An outline and its courtyards.
pub type Part = (Vec<DVec2>, Vec<Vec<DVec2>>);

/// An existing building in plan, model metres.
#[derive(Clone, Debug)]
pub struct Building {
    pub id: ElementId,
    /// Its outline; a mass shaped by hand has a part per face it stands on.
    pub parts: Vec<Part>,
    pub existing: Existing,
}

impl Building {
    fn holds(&self, p: DVec2) -> bool {
        self.parts
            .iter()
            .any(|(b, holes)| contains(b, p) && !holes.iter().any(|h| contains(h, p)))
    }

    fn loops(&self) -> impl Iterator<Item = &Vec<DVec2>> {
        self.parts
            .iter()
            .flat_map(|(b, holes)| std::iter::once(b).chain(holes))
    }
}

/// What a mass covers in plan: the outline of its walls, or, shaped by
/// hand, the faces it stands on.
pub fn mass_parts(m: &FreeMesh) -> Vec<Part> {
    let flat = |v: DVec3| (m.origin + m.to_model(v)).truncate();
    if let Some(f) = m.live_form() {
        return vec![(
            f.outline.iter().map(|p| flat(p.extend(0.0))).collect(),
            vec![],
        )];
    }
    let at: Vec<DVec3> = m.mesh.vertices.iter().map(|v| m.to_model(*v)).collect();
    let low = at.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    let ring = |f: &Vec<u32>| -> Vec<DVec2> {
        f.iter()
            .filter_map(|i| at.get(*i as usize))
            .map(|p| (m.origin + *p).truncate())
            .collect()
    };
    let area = |p: &[DVec2]| creabim_core::polygon::signed_area2(p).abs() / 2.0;
    let all = |on_ground: bool| -> Vec<Part> {
        m.mesh
            .faces
            .iter()
            .filter(|f| {
                !on_ground
                    || f.iter()
                        .all(|i| at.get(*i as usize).is_some_and(|p| p.z < low + 0.05))
            })
            .map(ring)
            .filter(|r| r.len() >= 3 && area(r) > 1e-6)
            .map(|r| (r, vec![]))
            .collect()
    };
    let base = all(true);
    if base.is_empty() {
        all(false)
    } else {
        base
    }
}

fn of(e: &Element) -> Option<Building> {
    let (parts, existing) = match &e.kind {
        ElementKind::Site(s) => match &s.form {
            SiteForm::Building {
                boundary,
                holes,
                existing,
            } => (vec![(boundary.clone(), holes.clone())], existing.clone()),
            _ => return None,
        },
        ElementKind::FreeMesh(m) => (mass_parts(m), m.existing()?.clone()),
        _ => return None,
    };
    Some(Building {
        id: e.id,
        parts,
        existing,
    })
}

pub fn of_id(model: &Model, id: ElementId) -> Option<Building> {
    of(model.get(id)?)
}

pub fn all(model: &Model) -> Vec<Building> {
    model.iter().filter_map(of).collect()
}

/// The outlines of the buildings standing on the plot.
pub fn on_plot(model: &Model) -> Vec<Part> {
    all(model)
        .into_iter()
        .filter(|b| !b.existing.neighbour)
        .flat_map(|b| b.parts)
        .collect()
}

/// The pieces of the segment `a`-`b` that bound the ground the `group`
/// covers together: where two of them meet there is no line between.
fn outer_pieces(a: DVec2, b: DVec2, group: &[&Building]) -> Vec<(DVec2, DVec2)> {
    let d = b - a;
    let len = d.length();
    if len < 1e-6 {
        return vec![];
    }
    let mut cuts = vec![0.0, 1.0];
    for l in group.iter().flat_map(|g| g.loops()) {
        for i in 0..l.len() {
            let (p, q) = (l[i], l[(i + 1) % l.len()]);
            // where a corner lies on it, and where an edge crosses it
            let t = (p - a).dot(d) / (len * len);
            if (0.0..=1.0).contains(&t) && p.distance(a + d * t) < 0.02 {
                cuts.push(t);
            }
            let e = q - p;
            let den = d.perp_dot(e);
            if den.abs() > 1e-9 {
                let t = (p - a).perp_dot(e) / den;
                let u = (p - a).perp_dot(d) / den;
                if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                    cuts.push(t);
                }
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    let side = d.perp() / len * 0.02;
    let covered = |p: DVec2| group.iter().any(|g| g.holds(p));
    let mut out: Vec<(DVec2, DVec2)> = vec![];
    for w in cuts.windows(2) {
        if (w[1] - w[0]) * len < 1e-6 {
            continue;
        }
        let mid = a + d * (w[0] + w[1]) / 2.0;
        if covered(mid + side) == covered(mid - side) {
            continue;
        }
        let (p, q) = (a + d * w[0], a + d * w[1]);
        match out.last_mut().filter(|l| l.1.distance(p) < 1e-6) {
            Some(l) => l.1 = q,
            None => out.push((p, q)),
        }
    }
    out
}

/// Building `b` as the site plan draws it: its hatch, and its outline but
/// where it meets another of its `kin`.
pub fn items(b: &Building, kin: &[&Building]) -> Vec<PlanItem> {
    let mut out = vec![];
    let loops: Vec<Vec<DVec2>> = b.loops().cloned().collect();
    for (p, q) in crate::parts::pattern_lines(&b.existing.pattern, &loops) {
        out.push(PlanItem::Line {
            id: b.id,
            pen: Pen::Fine,
            a: p,
            b: q,
        });
    }
    let mut group = vec![b];
    group.extend(kin.iter().filter(|k| k.id != b.id));
    for l in &loops {
        for i in 0..l.len() {
            for (p, q) in outer_pieces(l[i], l[(i + 1) % l.len()], &group) {
                out.push(PlanItem::Line {
                    id: b.id,
                    pen: Pen::Drafted(b.existing.look),
                    a: p,
                    b: q,
                });
            }
        }
    }
    out
}

/// Every existing building `model` shows, the wings of one drawn as one.
pub fn site_items(model: &Model) -> Vec<PlanItem> {
    let all = all(model);
    all.iter()
        .flat_map(|b| {
            let kin: Vec<&Building> = all
                .iter()
                .filter(|k| k.existing.neighbour == b.existing.neighbour)
                .collect();
            items(b, &kin)
        })
        .collect()
}
