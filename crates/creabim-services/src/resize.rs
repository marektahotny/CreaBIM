//! Návrh najmenšieho vyhovujúceho rozmeru (George 2026-12-20): where a
//! statics check finds a member, footing or hanger that does not pass, the
//! smallest size of the real catalogue (or the next 50 mm step of a cast
//! element) with which the same check passes. Each size is tried by
//! computing the check again with it in a copy of the model, so its own
//! weight and stiffness count. It is only offered: the designer takes it
//! over by a button, the model is never changed on its own.

use creabim_core::framing::{self, SectionData};
use creabim_core::{Element, ElementId, Model, Transaction};

/// A size proposed for one element or a group of the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    /// What it is for: "D-03 krokva", "Pätka P-2".
    pub name: String,
    pub ids: Vec<ElementId>,
    /// The size now and the one proposed; none when nothing of the
    /// catalogue (or up to the largest step tried) passes.
    pub from: String,
    pub to: Option<String>,
    /// The check's utilisation with the proposed size.
    pub util: Option<f64>,
    /// Why there is none, or what to mind after taking it.
    pub note: String,
    /// The elements as they become: replace them in the model to take it.
    pub after: Vec<Element>,
}

impl Proposal {
    /// "D-03 krokva: 100/160, návrh KVH 100 × 240 (využitie 0,87)".
    pub fn text(&self) -> String {
        match (&self.to, self.util) {
            (Some(to), Some(u)) => format!(
                "{}: {}, návrh {} (využitie {})",
                self.name,
                self.from,
                to,
                format!("{u:.2}").replace('.', ",")
            ),
            (Some(to), None) => format!("{}: {}, návrh {}", self.name, self.from, to),
            _ => format!("{}: {} – {}", self.name, self.from, self.note),
        }
    }

    /// The edit that takes it over, none when there is nothing to take.
    pub fn transaction(&self, model: &Model) -> Option<Transaction> {
        if self.to.is_none() || self.after.is_empty() {
            return None;
        }
        let mut tx = Transaction::new("Návrh rozmeru zo statiky");
        for a in &self.after {
            let before = model.get(a.id)?.clone();
            if before != *a {
                tx = tx.replace(before, a.clone());
            }
        }
        (!tx.ops.is_empty()).then_some(tx)
    }
}

/// A copy of `model` with `after` in place of the elements of the same id.
pub fn with(model: &Model, after: &[Element]) -> Option<Model> {
    let mut m = model.clone();
    let mut tx = Transaction::new("návrh");
    for a in after {
        tx = tx.replace(m.get(a.id)?.clone(), a.clone());
    }
    tx.apply(&mut m).ok()?;
    Some(m)
}

/// The timber members `ids` with the section `s` (its name, the members'
/// grade kept), as they become.
pub fn timber_as(model: &Model, ids: &[ElementId], s: &SectionData) -> Vec<Element> {
    ids.iter()
        .filter_map(|id| {
            let mut e = model.get(*id)?.clone();
            let mut f = framing::of(&e)?.clone();
            f.section = s.name.clone();
            framing::apply(&mut e, f);
            Some(e)
        })
        .collect()
}

/// The smallest section of `sizes` (least area, the deeper of equal)
/// with which `passes` says the check passes, with fewer checks than one
/// each: for each width the least height by halving (a deeper section of
/// the same width passes when a shallower one does), skipping what is
/// not smaller than the best found. `passes` gives the utilisation when
/// it passes, none when not.
pub fn smallest<T>(
    sizes: &[SectionData],
    mut passes: impl FnMut(usize) -> Option<(f64, T)>,
) -> Option<(usize, f64, T)> {
    let mut widths: Vec<f64> = vec![];
    for s in sizes {
        if !widths.iter().any(|w| (w - s.b).abs() < 1e-6) {
            widths.push(s.b);
        }
    }
    let mut best: Option<(usize, f64, T)> = None;
    for w in widths {
        // this width's sizes, the shallowest first
        let mut idx: Vec<usize> = (0..sizes.len())
            .filter(|&i| (sizes[i].b - w).abs() < 1e-6)
            .collect();
        idx.sort_by(|a, b| sizes[*a].h.total_cmp(&sizes[*b].h));
        let area = |i: usize| sizes[i].area;
        let better = |i: usize, best: &Option<(usize, f64, T)>| match best {
            None => true,
            Some((j, _, _)) => {
                area(i) < area(*j) - 1e-12
                    || ((area(i) - area(*j)).abs() <= 1e-12 && sizes[i].h > sizes[*j].h)
            }
        };
        idx.retain(|&i| better(i, &best));
        if idx.is_empty() {
            continue;
        }
        // the deepest must pass, else none of this width does
        let (mut lo, mut hi) = (0usize, idx.len() - 1);
        let Some(top) = passes(idx[hi]) else { continue };
        let mut found = (idx[hi], top.0, top.1);
        while lo < hi {
            let mid = (lo + hi) / 2;
            match passes(idx[mid]) {
                Some((u, t)) => {
                    found = (idx[mid], u, t);
                    hi = mid;
                }
                None => lo = mid + 1,
            }
        }
        if better(found.0, &best) {
            best = Some(found);
        }
    }
    best
}

/// What to mind about a glued laminated section made to measure: widths
/// 60 and 80 mm only in an even number of pieces (the maker's
/// configurator), empty otherwise.
pub fn glulam_note(grade: &str, s: &SectionData) -> String {
    if grade.trim().to_uppercase().starts_with("GL") && s.b <= 0.08 + 1e-9 {
        "šírku 60 a 80 mm lepeného dreva vyrábajú len v párnom počte kusov; štíhly nosník musí byť bočne držaný (záklop)".into()
    } else {
        String::new()
    }
}

/// The next multiple of `step` at or above `v` (m), past rounding noise.
pub fn step_up(v: f64, step: f64) -> f64 {
    ((v / step) - 1e-6).ceil() * step
}

/// "0,65" for 0.65 m.
pub fn m2(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_round_up_to_the_next_50_mm() {
        assert!((step_up(0.60, 0.05) - 0.60).abs() < 1e-9);
        assert!((step_up(0.601, 0.05) - 0.65).abs() < 1e-9);
        assert!((step_up(0.35000001, 0.05) - 0.35).abs() < 1e-9);
    }

    #[test]
    fn the_smallest_by_halving_is_the_least_area_that_passes() {
        let sizes = framing::timber_sizes();
        // passes when the section modulus reaches a value
        let need = 0.0012;
        let got = smallest(&sizes, |i| {
            (sizes[i].wy >= need).then_some((need / sizes[i].wy, ()))
        })
        .unwrap();
        let want = sizes.iter().position(|s| s.wy >= need).unwrap();
        assert!(
            (sizes[got.0].area - sizes[want].area).abs() < 1e-12,
            "{} {}",
            sizes[got.0].name,
            sizes[want].name
        );
        assert!(smallest(&sizes, |_| None::<(f64, ())>).is_none());
    }

    #[test]
    fn a_glulam_class_is_read_from_its_own_table() {
        use crate::statics::{value, T_TIMBER};
        let t = creabim_core::fireparams::parse(concat!(
            "#table stat_timber\n#columns key\tfm_k\nC24\t24\n",
            "#table stat_glulam\n#columns key\tfm_k\nGL24h\t24\nGL28h\t28\n",
        ));
        assert_eq!(value(&t, T_TIMBER, "C24", "fm_k"), Some(24.0));
        assert_eq!(value(&t, T_TIMBER, "GL28h", "fm_k"), Some(28.0));
        assert_eq!(value(&t, T_TIMBER, "GL99", "fm_k"), None);
    }

    #[test]
    fn timber_sizes_go_from_the_smallest() {
        let v = framing::timber_sizes();
        assert!(!v.is_empty());
        for w in v.windows(2) {
            assert!(w[0].area <= w[1].area + 1e-12);
        }
    }
}
