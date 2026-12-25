//! The build-ups of the constructions a sheet of sections cuts (skladby
//! konštrukcií, George 2026-12-12): each build-up's mark (P-2, S-1…) and
//! under it its layers one a row, top down (a wall's outside in), each
//! with its thickness beside it. A plain table, so its columns are
//! dragged on the sheet as any table's, and it follows the model live.

use crate::schedule::{Column, Row, Schedule};
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model, ScheduleCategory};

/// One build-up as the table lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct BuildUp {
    /// The marks of the elements built so ("P-2"), as their tags show.
    pub mark: String,
    pub assembly: ElementId,
    /// Each layer's words and thickness, m, from the top (outside).
    pub layers: Vec<(String, f64)>,
}

/// Is the element one whose build-up the table lists: a floor, ceiling,
/// roof or soffit, or anything marked (a marked wall)?
fn listed(e: &creabim_core::Element) -> bool {
    matches!(
        e.kind,
        ElementKind::Slab(_)
            | ElementKind::Roof(_)
            | ElementKind::Ceiling(_)
            | ElementKind::Soffit(_)
    ) || e.mark.as_deref().is_some_and(|m| !m.trim().is_empty())
}

/// Natural order of marks: P-2 before P-10.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<(u64, String)> {
        s.split(|c: char| !c.is_ascii_alphanumeric())
            .map(|p| (p.parse::<u64>().unwrap_or(u64::MAX), p.to_string()))
            .collect()
    };
    key(a).cmp(&key(b))
}

/// A thickness as the table writes it: "60 mm", tenths where it is not
/// a whole millimetre ("1,5 mm").
pub fn mm(t: f64) -> String {
    let v = t * 1000.0;
    if (v - v.round()).abs() < 1e-6 {
        format!("{:.0} mm", v)
    } else {
        format!("{v:.1} mm").replace('.', ",")
    }
}

/// The build-ups of the elements `cut` (every element's when none), each
/// mark and build-up once, by mark.
pub fn build_ups(model: &Model, cut: Option<&[ElementId]>) -> Vec<BuildUp> {
    let mut out: Vec<BuildUp> = vec![];
    for e in model.iter() {
        if !listed(e) || cut.is_some_and(|c| !c.contains(&e.id)) {
            continue;
        }
        let Some((ae, a)) = creabim_core::assembly_of(model, e) else {
            continue;
        };
        let mark = e.mark.clone().unwrap_or_default().trim().to_string();
        if out.iter().any(|b| b.mark == mark && b.assembly == ae.id) {
            continue;
        }
        let layers = a
            .layers
            .iter()
            .filter(|l| l.thickness > 0.0)
            .map(|l| {
                let words = l
                    .material
                    .and_then(|m| model.get(m))
                    .map(|m| tr(m.name.trim()))
                    .unwrap_or_else(|| tr("Air gap"));
                (words, l.thickness)
            })
            .collect();
        out.push(BuildUp {
            mark,
            assembly: ae.id,
            layers,
        });
    }
    // the marked first, by mark; the unmarked after them
    out.sort_by(|a, b| {
        a.mark
            .is_empty()
            .cmp(&b.mark.is_empty())
            .then_with(|| natural(&a.mark, &b.mark))
    });
    out
}

/// The elements the cut sections beside the table fill; none (every
/// element) when it stands beside no section.
fn cut_beside(model: &Model, view: ElementId) -> Option<Vec<ElementId>> {
    let sections = crate::matlegend::sections_of(model, view);
    if sections.is_empty() {
        return None;
    }
    let mut out: Vec<ElementId> = vec![];
    for s in &sections {
        for (id, h) in crate::section::cut_fills(model, *s).iter() {
            // (a crossed system lintel has no build-up)
            if *h != creabim_core::Hatch::Empty && !out.contains(id) {
                out.push(*id);
            }
        }
    }
    Some(out)
}

/// The table of build-ups the view `view` shows: those of what the
/// sections on its sheet cut (every one's when it stands beside none, or
/// for no view).
pub fn schedule(model: &Model, view: Option<ElementId>) -> Schedule {
    let cut = view.and_then(|v| cut_beside(model, v));
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let mut rows = vec![];
    for b in build_ups(model, cut.as_deref()) {
        // an unmarked one: its build-up's name over its layers
        if b.mark.is_empty() {
            let name = model
                .get(b.assembly)
                .map(|a| tr(a.name.trim()))
                .unwrap_or_default();
            rows.push(Row {
                id: b.assembly,
                cells: vec![String::new(), name, String::new()],
                group: false,
            });
        }
        let mark = b.mark.clone();
        for (i, (words, t)) in b.layers.iter().enumerate() {
            rows.push(Row {
                id: b.assembly,
                cells: vec![
                    if i == 0 { mark.clone() } else { String::new() },
                    words.clone(),
                    mm(*t),
                ],
                group: false,
            });
        }
    }
    let listed = rows.len();
    Schedule {
        category: ScheduleCategory::BuildUpLegend,
        columns: vec![
            col("Mark", 18.0, false),
            col("Layer", 80.0, false),
            col("Thickness", 20.0, true),
        ],
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every floor of the starter house is listed once by its build-up,
    /// its layers top down with their thicknesses.
    #[test]
    fn each_build_up_is_listed_once_with_its_layers() {
        let m = creabim_core::starter::starter_house();
        let all = build_ups(&m, None);
        assert!(!all.is_empty());
        for (i, b) in all.iter().enumerate() {
            assert!(!b.layers.is_empty());
            assert!(!all[..i]
                .iter()
                .any(|x| x.mark == b.mark && x.assembly == b.assembly));
        }
        assert_eq!(mm(0.06), "60 mm");
        assert_eq!(mm(0.0015), "1,5 mm");
    }

    /// Beside no section the table lists every build-up; given what a
    /// section cuts, only theirs.
    #[test]
    fn only_what_the_sections_cut() {
        let m = creabim_core::starter::starter_house();
        let all = build_ups(&m, None);
        let one = m
            .iter()
            .find(|e| {
                matches!(e.kind, ElementKind::Slab(_)) && creabim_core::assembly_of(&m, e).is_some()
            })
            .expect("a slab with a build-up");
        let some = build_ups(&m, Some(&[one.id]));
        assert_eq!(some.len(), 1);
        assert!(all.len() >= some.len());
    }
}
