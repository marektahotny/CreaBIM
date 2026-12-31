//! The figures of the excavations: the parts whose bottom lies at one
//! level, numbered, as the school sheet on ČSN 01 3420 George gave
//! (2026-12-31, VY_32_INOVACE_SV_POS_19) sets them. A main figure is dug
//! from the ground (a pit, a trench without one) and numbered from 1, a
//! part figure from a pit's bottom (its trenches and shafts) and numbered
//! from 10; no number is met twice.

use crate::plan::PlanItem;
use creabim_core::earthworks::{Dug, Trench, Work};
use creabim_core::footing::FootingKind;
use creabim_core::polygon::contains;
use creabim_core::{ElementId, Model, Tag, View};
use glam::DVec2;

/// A part of the excavations with its bottom at one level.
#[derive(Clone, Debug, PartialEq)]
pub struct Figure {
    pub number: usize,
    pub main: bool,
    /// The pit, or the footings its trenches are for.
    pub ids: Vec<ElementId>,
    /// Its bottom, absolute.
    pub bottom: f64,
    /// Soil dug, m³ (a pit's without its topsoil).
    pub volume: f64,
}

fn area(o: &[DVec2]) -> f64 {
    creabim_core::polygon::signed_area2(o).abs() / 2.0
}

/// Do two trenches run into each other?
fn meet(a: &[DVec2], b: &[DVec2]) -> bool {
    let on = |p: &[DVec2], q: &[DVec2]| {
        p.iter().any(|x| {
            contains(q, *x)
                || (0..q.len()).any(|i| {
                    let (a, b) = (q[i], q[(i + 1) % q.len()]);
                    creabim_core::footing::segment_distance(*x, a, b) < 0.005
                })
        })
    };
    on(a, b) || on(b, a) || creabim_core::earthworks::touch(a, b)
}

/// The trenches in groups that run into each other at one depth.
fn groups(all: &[Trench]) -> Vec<Vec<&Trench>> {
    let mut of: Vec<usize> = (0..all.len()).collect();
    for i in 0..all.len() {
        for j in 0..i {
            let same = (all[i].bottom - all[j].bottom).abs() < 1e-3;
            let one = all[i].id == all[j].id || same && meet(&all[i].outline, &all[j].outline);
            if of[i] != of[j] && one {
                let (from, to) = (of[i], of[j]);
                of.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
            }
        }
    }
    let mut keys: Vec<usize> = vec![];
    for g in &of {
        if !keys.contains(g) {
            keys.push(*g);
        }
    }
    keys.iter()
        .map(|k| {
            (0..all.len())
                .filter(|i| of[*i] == *k)
                .map(|i| &all[i])
                .collect()
        })
        .collect()
}

/// The figures in the order of their numbers: the pits, largest first, the
/// trenches outside every pit, then those in the pits, pit by pit.
pub fn figures(model: &Model) -> Vec<Figure> {
    let mut out = numbered(model);
    let (_, taken) = creabim_core::earthworks::schedule(model);
    for f in &mut out {
        if let Some(t) = taken.iter().find(|t| t.pit && f.ids == [t.id]) {
            f.volume = t.cut;
        }
    }
    out
}

/// [`figures`] with the pits' volumes left out, which take a count of the
/// whole ground.
pub(super) fn numbered(model: &Model) -> Vec<Figure> {
    let ground = Dug::of(model);
    let mut pits: Vec<(ElementId, &Work)> = ground.pits().collect();
    pits.sort_by(|a, b| area(&b.1.outline).total_cmp(&area(&a.1.outline)));
    let all = super::dug(model);
    let mut subs: Vec<(usize, Figure)> = groups(&all)
        .into_iter()
        .map(|of| {
            let mut ids: Vec<ElementId> = vec![];
            for t in &of {
                if !ids.contains(&t.id) {
                    ids.push(t.id);
                }
            }
            let pit = pits.iter().position(|(_, w)| {
                of.iter()
                    .any(|t| t.outline.iter().any(|p| contains(&w.outline, *p)))
            });
            // (a pile is bored, not dug out)
            let volume = of
                .iter()
                .filter(|t| t.kind != FootingKind::Pile)
                .map(|t| area(&t.outline) * t.depth)
                .sum();
            let f = Figure {
                number: 0,
                main: pit.is_none(),
                ids,
                bottom: of[0].bottom,
                volume,
            };
            (pit.unwrap_or(0), f)
        })
        .collect();
    subs.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.volume.total_cmp(&a.1.volume)));
    let mut out: Vec<Figure> = pits
        .iter()
        .map(|(id, w)| Figure {
            number: 0,
            main: true,
            ids: vec![*id],
            bottom: w.z,
            volume: 0.0,
        })
        .collect();
    let (main, part): (Vec<_>, Vec<_>) = subs.into_iter().map(|s| s.1).partition(|f| f.main);
    out.extend(main);
    let mains = out.len();
    out.extend(part);
    let first = (mains / 10 + 1) * 10;
    for (i, f) in out.iter_mut().enumerate() {
        f.number = if i < mains { i + 1 } else { first + i - mains };
    }
    out
}

/// The figure tag `t` of an excavation plan `view` marks, if it is one: a
/// tag of an underside.
pub fn figure_of(model: &Model, view: &View, t: &Tag) -> Option<Figure> {
    if !super::is_plan(view) || !t.underside {
        return None;
    }
    numbered(model)
        .into_iter()
        .find(|f| f.ids.contains(&t.host))
}

impl Figure {
    /// Its bottom's level, as its box reads.
    pub fn level(&self, model: &Model) -> String {
        let pattern = creabim_core::annotation::SPOT_PATTERN;
        creabim_core::annotation::spot_text(model, pattern, self.bottom)
    }

    /// Its number: a main figure's over the box and larger, a part
    /// figure's beside it, off the leader from `anchor`. `text` is what
    /// the box at `at` reads.
    pub fn number_item(
        &self,
        id: ElementId,
        anchor: DVec2,
        at: DVec2,
        text: &str,
        look: &crate::annotation::TextLook,
        mm: f64,
    ) -> PlanItem {
        let g = crate::annotate::tag_geometry(at, at, None, text, false, look, mm);
        let (lo, hi) = g
            .outline
            .iter()
            .fold((at, at), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let size = look.size * if self.main { 2.0 } else { 1.0 };
        let (at, align) = if self.main {
            let up = hi.y + (size / 2.0 + 1.2) * mm;
            (DVec2::new(at.x, up), crate::paper::Anchor::Middle)
        } else if anchor.x < lo.x {
            (DVec2::new(hi.x + mm, at.y), crate::paper::Anchor::Start)
        } else {
            (DVec2::new(lo.x - mm, at.y), crate::paper::Anchor::End)
        };
        PlanItem::Text {
            id,
            at,
            text: self.number.to_string(),
            size,
            align,
            mm,
            rgb: look.rgb,
            bold: false,
        }
    }
}
