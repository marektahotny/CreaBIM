//! The downpipes drawn on the roof as sheet metal (the architect's
//! klampiarske prvky) as the ZTI plans show them, the rainwater stacks of
//! the building (George 2026-12-13, his sample drawings):
//!
//! - the foundations' plan: a circle at its foot, its arrow up, its mark
//!   and size on a line with a leader ("D3-110") and, where no rainwater
//!   pipe leads it on underground, "Vyviesť nad rastlým terénom";
//! - each storey it runs down: the circle, its arrows by the stacks' rules
//!   (up into the level over it, down too where it goes on under the
//!   storey), the same label;
//! - the roof: the gutter's outlet, its elbow and the offset to the
//!   facade with the socket of the elbow down it, the circle on the
//!   facade and its arrow down, its mark beside the outlet.
//!
//! Its foot is a node a rainwater pipe drawn in the ZTI plans catches, so
//! the rainwater may be led on (to soakaway blocks); then the note is
//! left out and the size is that pipe's.

use crate::plan::PlanItem;
use creabim_core::flashing::{DownpipeProfile, FlashingItem};
use creabim_core::mep::SystemKind;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// A downpipe as the ZTI plans draw it.
#[derive(Clone, Debug)]
pub struct Foot {
    pub id: ElementId,
    /// Under the gutter's outlet, in plan.
    pub outlet: DVec2,
    /// Where it runs down the facade, in plan (its foot's place).
    pub foot: DVec2,
    /// Where it starts running straight down, absolute m.
    pub upright_top: f64,
    /// Its own size: a round one's diameter, a square one's side, mm.
    pub own_mm: f64,
    pub profile: DownpipeProfile,
    /// The rainwater pipe's outside diameter written at it, mm: of the
    /// pipe leading it on underground, else 110.
    pub size_mm: f64,
    /// A rainwater pipe leads it on from its foot.
    pub led_away: bool,
    /// Its water runs out on a terrace or a lower roof.
    pub onto_roof: bool,
    /// Its axis, top down, when it goes its own way; empty otherwise.
    pub way: Vec<glam::DVec3>,
    /// Its foot's height, absolute m.
    pub foot_z: f64,
    /// Off the facade, away from the roof, in plan.
    pub out: DVec2,
    /// Along the facade, away from the middle of the downpipes (to the
    /// corner it stands by).
    pub away: DVec2,
    /// Its mark among the rainwater stacks ("D3").
    pub mark: String,
}

impl Foot {
    /// What its label says: "D3-110".
    pub fn text(&self) -> String {
        format!("{}-{}", self.mark, n(self.size_mm))
    }

    /// It as a storey between `lo` and `hi` has it: standing where it
    /// comes through the storey's floor, the offsets in the storey.
    pub fn in_storey(&self, lo: f64, hi: f64) -> (Foot, Vec<(DVec2, DVec2)>) {
        let at = crate::flashing::at_height(&self.way, lo.max(self.foot_z));
        let steps = steps(&self.way, lo, hi);
        let foot = at.unwrap_or(self.foot);
        (
            Foot {
                foot,
                ..self.clone()
            },
            steps,
        )
    }

    /// It as the roof plan has it: standing where its first offset ends,
    /// and the offsets under that.
    pub fn from_above(&self) -> (Foot, Vec<(DVec2, DVec2)>) {
        let mut steps = steps(&self.way, f64::MIN, f64::MAX);
        if steps.is_empty() {
            return (self.clone(), steps);
        }
        let foot = steps.remove(0).1;
        (
            Foot {
                foot,
                ..self.clone()
            },
            steps,
        )
    }
}

/// The offsets of a way down that start between two heights, in plan.
fn steps(way: &[glam::DVec3], lo: f64, hi: f64) -> Vec<(DVec2, DVec2)> {
    way.windows(2)
        .filter(|w| w[0].z > lo && w[0].z <= hi)
        .map(|w| (w[0].truncate(), w[1].truncate()))
        .filter(|(a, b)| a.distance(*b) > 1e-3)
        .collect()
}

/// Offsets drawn as the plan draws the pipe: the piece from circle to
/// circle.
pub fn step_items(f: &Foot, steps: &[(DVec2, DVec2)], rgb: [f32; 3]) -> Vec<PlanItem> {
    let r = f.own_mm / 2000.0;
    let mut out = vec![];
    for (a, b) in steps {
        let d = (*b - *a).normalize_or_zero() * r;
        if a.distance(*b) > 2.0 * r {
            out.push(curve(f.id, vec![*a + d, *b - d], rgb, 0.18));
        }
        for p in [a, b] {
            if p.distance(f.foot) > 1e-6 {
                out.push(curve(f.id, circle(*p, r), rgb, 0.18));
            }
        }
    }
    out
}

fn n(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}").replace('.', ",")
    }
}

/// Each downpipe's place on the facade, in plan.
pub fn feet_places(model: &Model) -> Vec<(ElementId, DVec2)> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Flashing(f) => match &f.item {
                FlashingItem::Downpipe(d) if !d.onto_roof => {
                    let path = creabim_core::flashing::downpipe_path(model, d);
                    path.last().map(|p| (e.id, p.truncate()))
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// How near a rainwater pipe's end must be to a downpipe's foot to lead
/// it on, m (as [`crate::mep`] finds a pipe led away from a stack).
pub const REACH: f64 = 0.05;

/// The size the downpipe's rainwater pipe takes when none is drawn yet,
/// mm: the rainwater debris traps HL660/2, HL660/2-80 and HL660E take a
/// round downpipe of Ø 50–120 and a square one of 80–100 by their rings
/// into a DN110/125 pipe (HL katalóg 34 (CS), s. 252, George
/// 2026-12-10), the smaller of which is D110. A larger one keeps its own.
pub fn size_without_pipe(profile: DownpipeProfile, own_mm: f64) -> f64 {
    let takes = match profile {
        DownpipeProfile::Round => own_mm <= 120.0 + 1e-6,
        DownpipeProfile::Square => own_mm <= 100.0 + 1e-6,
    };
    if takes {
        110.0
    } else {
        own_mm
    }
}

/// The downpipes as the ZTI plans draw them.
pub fn feet(model: &Model) -> Vec<Foot> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Flashing(f) = &e.kind else {
            continue;
        };
        let FlashingItem::Downpipe(d) = &f.item else {
            continue;
        };
        let path = creabim_core::flashing::downpipe_path(model, d);
        let (Some(top), Some(last)) = (path.first(), path.last()) else {
            continue;
        };
        let foot = last.truncate();
        let upright_top = if path.len() >= 2 {
            path[path.len() - 2].z
        } else {
            top.z
        };
        // the rainwater pipes with an end at its foot
        let pipes: Vec<f64> = model
            .iter()
            .filter_map(|o| match &o.kind {
                ElementKind::Pipe(p) if p.kind() == SystemKind::Storm => {
                    let near = p.start.truncate().distance(foot) < REACH
                        || p.end.truncate().distance(foot) < REACH;
                    near.then_some(p.outer_mm)
                }
                _ => None,
            })
            .collect();
        let led_away = crate::mep::led_away(model, foot);
        let size_mm = pipes
            .iter()
            .copied()
            .filter(|v| *v > 0.0)
            .reduce(f64::max)
            .unwrap_or_else(|| {
                if d.onto_roof {
                    d.size_mm
                } else {
                    size_without_pipe(d.profile, d.size_mm)
                }
            });
        let Some(mark) = crate::mep::stack_mark_at(model, SystemKind::Storm, foot) else {
            continue;
        };
        out.push(Foot {
            id: e.id,
            outlet: top.truncate(),
            foot,
            upright_top,
            own_mm: d.size_mm,
            profile: d.profile,
            size_mm,
            led_away,
            onto_roof: d.onto_roof,
            foot_z: last.z,
            way: if d.route.is_some() {
                path.clone()
            } else {
                vec![]
            },
            out: creabim_core::flashing::downpipe_outward(model, d)
                .and_then(|v| v.try_normalize())
                .unwrap_or(DVec2::NEG_X),
            away: DVec2::ZERO,
            mark,
        });
    }
    // their middle: each one's label leans out to its corner
    if !out.is_empty() {
        let mid = out.iter().map(|f| f.foot).sum::<DVec2>() / out.len() as f64;
        for f in &mut out {
            let t = f.out.perp();
            f.away = if (f.foot - mid).dot(t) < 0.0 { -t } else { t };
        }
    }
    out
}

/// How a plan shows a downpipe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    /// Looking down on the roof.
    Roof,
    /// A storey it runs down: its arrows up and down.
    Storey { up: bool, down: bool },
    /// The foundations under the storey it stands in: its foot, the
    /// rainwater pipe's way on from it.
    Foundations,
}

/// How the plan of `level` (seen from above: the roof plan) shows the
/// downpipe: in the storey whose floor the ground at its foot lies in
/// (the ground at its foot, else ±0,000) going up to the roof, and down
/// too where a rainwater pipe leads it on underground; in each storey
/// over that one it runs down through, up and down; in the level just
/// under that storey (the foundations) its foot, with its arrow up
/// (George 2026-12-13, his samples).
pub fn role(
    model: &Model,
    storeys: &crate::mep::Storeys,
    level: ElementId,
    from_above: bool,
    f: &Foot,
) -> Option<Role> {
    if from_above {
        return Some(Role::Roof);
    }
    // one ending on a terrace stands in the storey the terrace is by
    let ground = if f.onto_roof {
        f.foot_z
    } else {
        creabim_core::chimneycheck::terrain_at(model, f.foot).unwrap_or(0.0)
    };
    let levels = storeys.levels();
    // the storey the ground at its foot lies in: the highest whose floor
    // (from the top of the one under it) is at or under the ground
    let home = levels
        .iter()
        .filter(|s| storeys.floor_of(s.1) <= ground + 1e-6)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .or_else(|| levels.iter().min_by(|a, b| a.1.total_cmp(&b.1)))?;
    let me = levels.iter().find(|s| s.0 == level)?;
    if (me.1 - home.1).abs() < 1e-6 {
        return Some(Role::Storey {
            up: true,
            down: f.led_away,
        });
    }
    if me.1 > home.1 {
        // a storey over it, its floor under where the pipe runs down
        return (me.1 < f.upright_top - 0.05).then_some(Role::Storey {
            up: true,
            down: true,
        });
    }
    if f.onto_roof {
        return None;
    }
    // the level just under the storey it stands in
    let under = levels
        .iter()
        .filter(|s| s.1 < home.1 - 1e-6)
        .map(|s| s.1)
        .fold(f64::MIN, f64::max);
    ((me.1 - under).abs() < 1e-6).then_some(Role::Foundations)
}

/// The rainwater colour of the drawing: its system's.
pub fn colour() -> [f32; 3] {
    let c = creabim_core::mep::systems()
        .iter()
        .find(|s| s.kind == SystemKind::Storm)
        .map_or(0x0e7490, |s| s.color);
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
    ]
}

/// The mark's letter, larger, and the rest, as the samples write it
/// ("D" 3.5 mm, "3-110" 2.5 mm).
const BIG: f64 = 3.5;
const SMALL: f64 = 2.5;
/// The note under the line, mm.
const NOTE: f64 = 2.0;

fn width(text: &str, size: f64) -> f64 {
    crate::annotation::TextLook {
        size,
        ..Default::default()
    }
    .width(text)
}

fn curve(id: ElementId, points: Vec<DVec2>, rgb: [f32; 3], width: f64) -> PlanItem {
    PlanItem::Curve {
        id,
        points,
        rgb,
        dashed: false,
        width,
    }
}

fn circle(at: DVec2, r: f64) -> Vec<DVec2> {
    (0..=32)
        .map(|i| at + DVec2::from_angle(i as f64 / 32.0 * std::f64::consts::TAU) * r)
        .collect()
}

/// The mark written from `at` (the start of its baseline), "D" larger,
/// the rest on the same baseline (a text's place is its middle).
fn mark_texts(f: &Foot, at: DVec2, rgb: [f32; 3], mm: f64) -> (Vec<PlanItem>, f64) {
    let text = f.text();
    let (big, small) = text.split_at(1);
    let wb = width(big, BIG);
    let out = vec![
        PlanItem::Text {
            id: f.id,
            at: at + DVec2::Y * 0.36 * BIG * mm,
            text: big.to_string(),
            size: BIG,
            align: crate::paper::Anchor::Start,
            mm,
            rgb: Some(rgb),
            bold: false,
        },
        PlanItem::Text {
            id: f.id,
            at: at + DVec2::new(wb, 0.36 * SMALL) * mm,
            text: small.to_string(),
            size: SMALL,
            align: crate::paper::Anchor::Start,
            mm,
            rgb: Some(rgb),
            bold: false,
        },
    ];
    (out, wb + width(small, SMALL))
}

/// Where its label was dragged in the view, paper mm.
fn moved(moves: &[creabim_core::LabelMove], id: ElementId) -> DVec2 {
    moves
        .iter()
        .find(|m| m.of == id && m.n == 0)
        .map_or(DVec2::ZERO, |m| m.by)
}

/// A storey's or the foundations' plan: the circle at its foot, its
/// arrows, its label on a line with a leader to the circle and the note
/// "Vyviesť nad rastlým terénom" under it where no pipe leads it on.
/// `along`: the ways rainwater pipes leave the foot; `written`: the
/// labels the arrows keep off.
#[allow(clippy::too_many_arguments)]
pub fn storey_items(
    f: &Foot,
    role: Role,
    along: &[DVec2],
    written: &[PlanItem],
    moves: &[creabim_core::LabelMove],
    rgb: [f32; 3],
    mm: f64,
) -> Vec<PlanItem> {
    let (up, down) = match role {
        Role::Storey { up, down } => (up, down),
        Role::Foundations => (true, false),
        Role::Roof => return vec![],
    };
    let mut out = vec![];
    let r = f.own_mm / 2000.0;
    out.push(curve(f.id, circle(f.foot, r), rgb, 0.35));
    // the label out off the facade towards its corner, its line's near
    // end where the leader comes in (the samples: up and out of the
    // corner)
    let home = f.out * 6.0 + f.away * 6.0;
    let end = f.foot + (home + moved(moves, f.id)) * mm;
    let (marks, w) = mark_texts(f, DVec2::ZERO, rgb, mm);
    let note = (!f.led_away).then(|| {
        let t = creabim_core::words::tr(if f.onto_roof {
            "Discharge onto the roof below"
        } else {
            "Discharge above the ground"
        });
        two_lines(&t)
    });
    let wn = note.as_ref().map_or(0.0, |l| {
        l.iter().map(|t| width(t, NOTE)).fold(0.0, f64::max)
    });
    let len = w.max(wn) + 1.0;
    // the text to the side of the end away from the circle
    let left = end.x < f.foot.x;
    let x0 = if left { end.x - len * mm } else { end.x };
    let base = DVec2::new(x0 + 0.5 * mm, end.y + 0.6 * mm);
    let mut label = vec![curve(
        f.id,
        vec![DVec2::new(x0, end.y), DVec2::new(x0 + len * mm, end.y)],
        rgb,
        0.18,
    )];
    let dir = (end - f.foot).normalize_or(DVec2::X);
    if end.distance(f.foot) > r + 0.5 * mm {
        label.push(curve(f.id, vec![f.foot + dir * r, end], rgb, 0.18));
    }
    for mut t in marks {
        if let PlanItem::Text { at, .. } = &mut t {
            *at += base;
        }
        label.push(t);
    }
    if let Some(lines) = note {
        for (i, l) in lines.into_iter().enumerate() {
            label.push(PlanItem::Text {
                id: f.id,
                at: DVec2::new(base.x, end.y - (0.6 + NOTE * (0.6 + 1.45 * i as f64)) * mm),
                text: l,
                size: NOTE,
                align: crate::paper::Anchor::Start,
                mm,
                rgb: Some(rgb),
                bold: false,
            });
        }
    }
    // the arrows off the pipes, the labels and its own label and leader
    let mut keep_off: Vec<DVec2> = along.to_vec();
    keep_off.push(dir);
    let mut clear: Vec<PlanItem> = written.to_vec();
    clear.extend(label.iter().cloned());
    for (a, b) in crate::mep::riser_arrow_lines(f.foot, r, up, down, &keep_off, &clear, mm) {
        out.push(curve(f.id, vec![a, b], rgb, 0.20));
    }
    out.extend(label);
    out
}

/// A note in two lines broken at the space nearest its middle, as the
/// samples write "Vyviesť nad / rastlým terénom".
fn two_lines(t: &str) -> Vec<String> {
    let mid = t.len() / 2;
    let cut = t
        .char_indices()
        .filter(|(_, c)| *c == ' ')
        .map(|(i, _)| i)
        .min_by_key(|i| i.abs_diff(mid));
    match cut {
        Some(i) => vec![t[..i].to_string(), t[i + 1..].to_string()],
        None => vec![t.to_string()],
    }
}

/// The roof plan: the gutter's outlet (a circle), the elbow under it (a
/// rhombus widening to the pipe), the offset to the facade, the socket of
/// the elbow down it, the circle on the facade and its arrow down; the
/// mark beside the outlet, out off the roof (the samples).
pub fn roof_items(
    f: &Foot,
    written: &[PlanItem],
    moves: &[creabim_core::LabelMove],
    rgb: [f32; 3],
    mm: f64,
) -> Vec<PlanItem> {
    let mut out = vec![];
    let r = f.own_mm / 2000.0;
    let thin = 0.18;
    out.push(curve(f.id, circle(f.outlet, r), rgb, thin));
    let run = f.foot - f.outlet;
    if run.length() > 2.0 * r + 1e-3 {
        let d = run.normalize();
        let n = d.perp();
        out.push(curve(f.id, circle(f.foot, r), rgb, thin));
        // the elbow under the outlet: a rhombus from the circle to the
        // pipe, 1.6 mm long, 1.2 mm wide
        let a = f.outlet + d * r;
        let tip = a + d * 1.6 * mm;
        let mid = a + d * 0.8 * mm;
        out.push(curve(
            f.id,
            vec![a, mid + n * 0.6 * mm, tip, mid - n * 0.6 * mm, a],
            rgb,
            0.35,
        ));
        // the offset, its socket at the elbow down the facade: a V open
        // up the run, 1.6 mm arms
        let b = f.foot - d * r;
        if b.distance(tip) > 1e-6 && (b - tip).dot(d) > 0.0 {
            out.push(curve(f.id, vec![tip, b], rgb, thin));
        }
        let arm = 1.6 * mm;
        for s in [1.0, -1.0] {
            let back = b - DVec2::from_angle(s * 35f64.to_radians()).rotate(d) * arm;
            out.push(curve(f.id, vec![back, b], rgb, 0.35));
        }
    }
    // the mark out off the roof beside the outlet
    let (marks, w) = mark_texts(f, DVec2::ZERO, rgb, mm);
    let gap = r + 1.0 * mm;
    let side = f.outlet + f.out * gap;
    let base = if f.out.x.abs() >= f.out.y.abs() {
        // a gutter along a side: the text level beside the outlet
        let x = if f.out.x < 0.0 {
            side.x - w * mm
        } else {
            side.x
        };
        DVec2::new(x, f.outlet.y - SMALL * 0.36 * mm)
    } else if f.out.y > 0.0 {
        DVec2::new(f.outlet.x - w / 2.0 * mm, side.y)
    } else {
        DVec2::new(f.outlet.x - w / 2.0 * mm, side.y - BIG * 0.75 * mm)
    } + moved(moves, f.id) * mm;
    let mut label = vec![];
    for mut t in marks {
        if let PlanItem::Text { at, .. } = &mut t {
            *at += base;
        }
        label.push(t);
    }
    // its arrow down off the offset and the labels
    let mut clear: Vec<PlanItem> = written.to_vec();
    clear.extend(label.iter().cloned());
    let back = [(f.outlet - f.foot).normalize_or_zero()];
    for (a, b) in crate::mep::riser_arrow_lines(f.foot, r, false, true, &back, &clear, mm) {
        out.push(curve(f.id, vec![a, b], rgb, 0.20));
    }
    out.extend(label);
    out
}

/// The downpipe whose label in a drawing is under `p` (paper `mm` a
/// drawing unit), for dragging it.
pub fn label_hit(model: &Model, items: &[PlanItem], p: DVec2, mm: f64) -> Option<ElementId> {
    items.iter().rev().find_map(|it| {
        let PlanItem::Text {
            id, at, text, size, ..
        } = it
        else {
            return None;
        };
        let downpipe = matches!(
            model.get(*id).map(|e| &e.kind),
            Some(ElementKind::Flashing(f)) if matches!(f.item, FlashingItem::Downpipe(_))
        );
        if !downpipe {
            return None;
        }
        let w = width(text, *size) * mm;
        let pad = 0.5 * mm;
        let (lo, hi) = (
            *at - DVec2::new(pad, 0.5 * size * mm + pad),
            *at + DVec2::new(w + pad, 0.5 * size * mm + pad),
        );
        (p.cmpge(lo).all() && p.cmple(hi).all()).then_some(*id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_downpipe_takes_d110_by_the_debris_traps_rings() {
        assert_eq!(size_without_pipe(DownpipeProfile::Round, 100.0), 110.0);
        assert_eq!(size_without_pipe(DownpipeProfile::Round, 75.0), 110.0);
        assert_eq!(size_without_pipe(DownpipeProfile::Round, 150.0), 150.0);
        assert_eq!(size_without_pipe(DownpipeProfile::Square, 100.0), 110.0);
        assert_eq!(size_without_pipe(DownpipeProfile::Square, 120.0), 120.0);
    }

    /// The foundations at −1,30, the ground floor at ±0, the roof level at
    /// +2,80; a hip roof with a gutter round it and a downpipe on it.
    fn house() -> (Model, [ElementId; 3], ElementId) {
        use creabim_core::flashing::Flashing;
        use creabim_core::{Element, Level, Transaction};
        let mut m = Model::new();
        let mut tx = Transaction::new("t");
        let mut ids = [ElementId::NIL; 3];
        for (i, (name, z, h)) in [
            ("Základy", -1.3, 0.88),
            ("1. NP", 0.0, 3.0),
            ("Strecha", 2.8, 3.0),
        ]
        .into_iter()
        .enumerate()
        {
            let l = Element::new(
                name,
                ElementKind::Level(Level {
                    elevation: z,
                    height: h,
                }),
            );
            ids[i] = l.id;
            tx = tx.insert(l);
        }
        let mut r = creabim_core::Roof::new(
            ids[1],
            vec![
                DVec2::new(0.0, 0.0),
                DVec2::new(10.0, 0.0),
                DVec2::new(10.0, 8.0),
                DVec2::new(0.0, 8.0),
            ],
            creabim_core::members::RoofShape::Hip,
        );
        r.overhang = 0.5;
        r.base_offset = 2.8;
        let eaves = r.eave_outline();
        let roof = Element::new("Roof", ElementKind::Roof(r));
        let mut trace = eaves.clone();
        trace.push(eaves[0]);
        let g = Element::new(
            "Žľab",
            ElementKind::Flashing(Flashing::gutter(ids[1], Some(roof.id), trace)),
        );
        let mut d = Flashing::downpipe(ids[1], g.id, 1.0);
        if let FlashingItem::Downpipe(x) = &mut d.item {
            x.bottom = -1.3;
        }
        let dp = Element::new("Zvod", ElementKind::Flashing(d));
        let did = dp.id;
        tx.insert(roof).insert(g).insert(dp).apply(&mut m).unwrap();
        (m, ids, did)
    }

    #[test]
    fn a_downpipe_is_a_rainwater_stack_in_the_zti_plans() {
        // George 2026-12-13, his samples: the foundations its foot with
        // the arrow up, the ground floor up to the roof, the roof plan
        let (mut m, [zak, np, roof_level], id) = house();
        let storeys = crate::mep::Storeys::new(&m);
        let feet = feet(&m);
        assert_eq!(feet.len(), 1);
        let f = &feet[0];
        assert_eq!(f.id, id);
        assert_eq!(f.text(), "D1-110");
        assert!(!f.led_away);
        assert_eq!(
            role(&m, &storeys, np, false, f),
            Some(Role::Storey {
                up: true,
                down: false
            })
        );
        assert_eq!(role(&m, &storeys, zak, false, f), Some(Role::Foundations));
        assert_eq!(role(&m, &storeys, roof_level, false, f), None);
        assert_eq!(role(&m, &storeys, roof_level, true, f), Some(Role::Roof));
        // its label: the mark, the size, the note
        let items = storey_items(f, Role::Foundations, &[], &[], &[], colour(), 0.05);
        let texts: Vec<String> = items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(texts[0], "D");
        assert_eq!(texts[1], "1-110");
        assert_eq!(texts.len(), 4, "{texts:?}");
        // a rainwater pipe D125 drawn on from its foot underground: the
        // note goes, the size is the pipe's, the ground floor's arrow
        // goes down too
        let foot = f.foot;
        let pipe = creabim_core::mep::Pipe {
            level: zak,
            system: "D".into(),
            start: foot.extend(0.5),
            end: (foot + DVec2::new(-3.0, 0.0)).extend(0.47),
            pipe_type: "KG".into(),
            nominal_mm: 125.0,
            outer_mm: 125.0,
            inner_mm: 118.0,
            height_mm: None,
            insulation_mm: 0.0,
            insulation_set: false,
            mark: None,
            marks: Vec::new(),
            turn45: None,
            fits: vec![],
        };
        creabim_core::Transaction::new("p")
            .insert(creabim_core::Element::new("D", ElementKind::Pipe(pipe)))
            .apply(&mut m)
            .unwrap();
        let f = &feet_after(&m);
        assert!(f.led_away);
        assert_eq!(f.text(), "D1-125");
        assert_eq!(
            role(&m, &storeys, np, false, f),
            Some(Role::Storey {
                up: true,
                down: true
            })
        );
        let items = storey_items(f, Role::Foundations, &[], &[], &[], colour(), 0.05);
        assert_eq!(
            items
                .iter()
                .filter(|it| matches!(it, PlanItem::Text { .. }))
                .count(),
            2
        );
    }

    fn feet_after(m: &Model) -> Foot {
        feet(m).remove(0)
    }

    #[test]
    fn the_note_breaks_as_the_samples_write_it() {
        assert_eq!(
            two_lines("Vyviesť nad rastlým terénom"),
            vec!["Vyviesť nad".to_string(), "rastlým terénom".to_string()]
        );
    }
}
