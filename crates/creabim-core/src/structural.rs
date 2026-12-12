//! The structural engineer's drawings (Statika, George 2026-11-23): what
//! carries the building and the positions its lintels and ring beams are
//! listed by, as the office's "výkres tvaru" marks them: K1, K2… for the
//! system lintels and P1, P2… for the reinforced concrete ones over the
//! openings (one position for openings with the same lintels), V1, V2…
//! for the ring beams by their section.

use crate::masonry::{self, RING_BEAM};
use crate::{Element, ElementId, ElementKind, Model};

/// One lintel position: the openings it lies over, alike.
#[derive(Clone, Debug, PartialEq)]
pub struct LintelPosition {
    /// `K1` (a system lintel) or `P1` (reinforced concrete).
    pub mark: String,
    /// What lies over each opening: `3× NP 1800/100`.
    pub label: String,
    /// The pieces' length, m.
    pub length: f64,
    /// The underside's height above ±0,000, m.
    pub underside: f64,
    /// The storey's name.
    pub storey: String,
    /// Each opening's lintel pieces (a piece with no opening its own).
    pub groups: Vec<Vec<ElementId>>,
}

/// One ring beam position: ring beams of one section.
#[derive(Clone, Debug, PartialEq)]
pub struct RingPosition {
    /// `V1`.
    pub mark: String,
    /// Width and depth, m.
    pub width: f64,
    pub depth: f64,
    /// Running length along the walls' axes, m.
    pub length: f64,
    pub beams: Vec<ElementId>,
}

/// Is `e` a ring beam (stužujúci veniec)?
pub fn is_ring_beam(e: &Element) -> bool {
    matches!(e.kind, ElementKind::Beam(_)) && e.name == RING_BEAM
}

/// Reinforced concrete by its material's name (not aerated concrete).
pub fn is_rc_material(model: &Model, material: Option<ElementId>) -> bool {
    let Some(e) = material.and_then(|m| model.get(m)) else {
        return false;
    };
    let n = e.name.to_lowercase();
    (n.contains("betón") || n.contains("beton") || n.contains("concrete"))
        && !n.contains("pórob")
        && !n.contains("porob")
        && !n.contains("aerated")
}

/// Is `e` a reinforced concrete beam between supports drawn as a beam
/// (a prievlak: wall–column, column–column, as the porch's), not a
/// lintel, a ring beam, a truss or a board round one? Listed and drawn
/// with the RC lintels as a P position (George 2026-12-11: "chýbajú
/// prievlaky medzi stenami a stĺpom a stĺpom a stĺpom … nie sú ani vo
/// výkaze prekladov"; his výkres tvaru marks such a member P10).
pub fn is_rc_beam(model: &Model, e: &Element) -> bool {
    let ElementKind::Beam(b) = &e.kind else {
        return false;
    };
    b.lintel.is_none()
        && b.framing.is_none()
        && b.piece.is_none()
        && crate::wrap::piece_of(e).is_none()
        && !is_ring_beam(e)
        && is_rc_material(model, b.material)
}

fn mm(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

/// The lintel positions of the model, lowest storey first, then by what
/// lies over the opening and its length.
pub fn lintel_positions(model: &Model) -> Vec<LintelPosition> {
    // pieces by the opening they span
    let mut groups: Vec<(Option<ElementId>, Vec<ElementId>)> = vec![];
    for e in model.iter() {
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let key = match &b.lintel {
            Some(l) => l.opening.or(Some(e.id)),
            None if is_rc_beam(model, e) => Some(e.id),
            None => continue,
        };
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(g) => g.1.push(e.id),
            None => groups.push((key, vec![e.id])),
        }
    }
    // (elevation, label, length mm, storey, underside, ids)
    let mut out: Vec<(f64, LintelPosition)> = vec![];
    for (_, ids) in groups {
        let Some(ElementKind::Beam(b)) = model.get(ids[0]).map(|e| &e.kind) else {
            continue;
        };
        let label = masonry::label(model, &ids);
        let length = ids
            .iter()
            .filter_map(|id| match model.get(*id).map(|e| &e.kind) {
                Some(ElementKind::Beam(b)) => Some(b.length()),
                _ => None,
            })
            .fold(0.0, f64::max);
        let underside = ids
            .iter()
            .filter_map(|id| match model.get(*id).map(|e| &e.kind) {
                Some(ElementKind::Beam(b)) => Some(b.top(model) - b.depth),
                _ => None,
            })
            .fold(f64::MAX, f64::min);
        let (z, storey) = model
            .get(b.level)
            .map_or((0.0, String::new()), |lv| match &lv.kind {
                ElementKind::Level(x) => (x.elevation, lv.name.clone()),
                _ => (0.0, lv.name.clone()),
            });
        let same = |p: &LintelPosition| {
            p.storey == storey
                && p.label == label
                && mm(p.length) == mm(length)
                && mm(p.underside) == mm(underside)
        };
        match out.iter_mut().find(|(_, p)| same(p)) {
            Some((_, p)) => p.groups.push(ids),
            None => out.push((
                z,
                LintelPosition {
                    mark: String::new(),
                    label,
                    length,
                    underside,
                    storey,
                    groups: vec![ids],
                },
            )),
        }
    }
    // the RC beams between supports after the lintels of their storey, so
    // that the lintels keep their numbers
    let is_beam = |p: &LintelPosition| {
        p.groups
            .first()
            .and_then(|g| g.first())
            .and_then(|id| model.get(*id))
            .is_some_and(|e| is_rc_beam(model, e))
    };
    out.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| is_beam(&a.1).cmp(&is_beam(&b.1)))
            .then_with(|| mm(a.1.length).cmp(&mm(b.1.length)))
            .then_with(|| a.1.label.cmp(&b.1.label))
    });
    // the system lintels (ceramic, aerated concrete…) K1, K2…, the
    // reinforced concrete ones P1, P2… (George 2026-12-10: "systémové
    // preklady označuj písmenami K, železobetónové písmenami P")
    let (mut k, mut r) = (0, 0);
    out.into_iter()
        .map(|(_, mut p)| {
            if is_cast(model, &p) {
                r += 1;
                p.mark = format!("P{r}");
            } else {
                k += 1;
                p.mark = format!("K{k}");
            }
            p
        })
        .collect()
}

/// Is position `p` a reinforced concrete lintel cast in place (its
/// pieces' lintel has a [`masonry::CastLintel`])?
pub fn is_cast(model: &Model, p: &LintelPosition) -> bool {
    p.groups.iter().flatten().any(|id| {
        model.get(*id).is_some_and(|e| {
            is_rc_beam(model, e)
                || matches!(&e.kind,
                    ElementKind::Beam(b) if b.lintel.as_ref().is_some_and(|l| l.cast.is_some()))
        })
    })
}

/// The ring beam positions: one for each section, widest and deepest
/// first as they come.
pub fn ring_positions(model: &Model) -> Vec<RingPosition> {
    let mut out: Vec<RingPosition> = vec![];
    for e in model.iter() {
        if !is_ring_beam(e) {
            continue;
        }
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        match out
            .iter_mut()
            .find(|p| mm(p.width) == mm(b.width) && mm(p.depth) == mm(b.depth))
        {
            Some(p) => {
                p.length += b.length();
                p.beams.push(e.id);
            }
            None => out.push(RingPosition {
                mark: String::new(),
                width: b.width,
                depth: b.depth,
                length: b.length(),
                beams: vec![e.id],
            }),
        }
    }
    out.sort_by(|a, b| {
        mm(b.width)
            .cmp(&mm(a.width))
            .then_with(|| mm(b.depth).cmp(&mm(a.depth)))
    });
    for (i, p) in out.iter_mut().enumerate() {
        p.mark = format!("V{}", i + 1);
    }
    out
}

/// One column position: columns of one section and the same heights.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnPosition {
    /// `S1`.
    pub mark: String,
    /// `250 × 250`.
    pub profile: String,
    /// Bottom (SH) and top (HH) above ±0,000, m.
    pub bottom: f64,
    pub top: f64,
    pub columns: Vec<ElementId>,
}

/// The column positions: RC columns (not the boards round a column, nor
/// the XPS beside one in a wall), lowest first.
pub fn column_positions(model: &Model) -> Vec<ColumnPosition> {
    let mut out: Vec<ColumnPosition> = vec![];
    for e in model.iter() {
        let ElementKind::Column(c) = &e.kind else {
            continue;
        };
        // a timber post or a steel column is a member of its own list
        if crate::wrap::piece_of(e).is_some()
            || c.in_wall.as_ref().is_some_and(|w| w.of.is_some())
            || c.framing.is_some()
        {
            continue;
        }
        let profile = c.profile.label();
        let (bottom, top) = c.span(model);
        match out
            .iter_mut()
            .find(|p| p.profile == profile && mm(p.bottom) == mm(bottom) && mm(p.top) == mm(top))
        {
            Some(p) => p.columns.push(e.id),
            None => out.push(ColumnPosition {
                mark: String::new(),
                profile,
                bottom,
                top,
                columns: vec![e.id],
            }),
        }
    }
    out.sort_by(|a, b| {
        mm(a.bottom)
            .cmp(&mm(b.bottom))
            .then_with(|| mm(a.top).cmp(&mm(b.top)))
            .then_with(|| a.profile.cmp(&b.profile))
    });
    for (i, p) in out.iter_mut().enumerate() {
        p.mark = format!("S{}", i + 1);
    }
    out
}

/// Does the structural drawing draw `e`: what carries (load-bearing
/// walls, columns, beams, slabs, footings, stairs) and what is written
/// on a drawing; partitions, doors and windows, furniture, fixtures,
/// rooms, pipes and the site are left out.
pub fn draws(model: &Model, e: &Element, rules: &masonry::MasonryRules) -> bool {
    match &e.kind {
        ElementKind::Wall(w) => w.curtain.is_none() && masonry::is_bearing(model, w, rules),
        ElementKind::Column(_)
        | ElementKind::Beam(_)
        | ElementKind::Slab(_)
        | ElementKind::Footing(_)
        | ElementKind::Stair(_)
        | ElementKind::Grid(_)
        | ElementKind::Level(_)
        | ElementKind::Dimension(_)
        | ElementKind::Note(_)
        | ElementKind::Guide(_) => true,
        // a tag on what is drawn
        ElementKind::Tag(t) => model.get(t.host).is_some_and(|h| draws(model, h, rules)),
        // the marks of the structural sections only
        ElementKind::View(v) => v.structural,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Beam, Level, Transaction};
    use glam::DVec2;

    #[test]
    fn ring_beams_of_one_section_are_one_position_with_their_length_summed() {
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let ring = |a: DVec2, b: DVec2, w: f64| {
            let mut x = Beam::new(l, a, b);
            x.width = w;
            x.depth = 0.25;
            Element::new(RING_BEAM, ElementKind::Beam(x))
        };
        Transaction::new("t")
            .insert(lv)
            .insert(ring(DVec2::ZERO, DVec2::new(10.0, 0.0), 0.3))
            .insert(ring(DVec2::new(10.0, 0.0), DVec2::new(10.0, 6.0), 0.3))
            .insert(ring(DVec2::new(5.0, 0.0), DVec2::new(5.0, 6.0), 0.2))
            .apply(&mut m)
            .unwrap();
        let p = ring_positions(&m);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].mark.as_str(), p[0].width), ("V1", 0.3));
        assert!((p[0].length - 16.0).abs() < 1e-9);
        assert_eq!((p[1].mark.as_str(), p[1].beams.len()), ("V2", 1));
    }
}
