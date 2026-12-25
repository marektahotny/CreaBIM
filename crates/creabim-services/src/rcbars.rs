//! The bar marks of the cast lintels and ring beams (výstuž prvku), from
//! their checks ([`crate::rclintel`]): the reinforcement drawing's first
//! stage (George 2026-12-09 "začni 1. etapou").
//!
//! - Bars straight inside the cover, the bottom ones as the check
//!   designed; the top ones of a lintel merged with a ring beam run on
//!   into it by a lap.
//! - Laps by STN EN 1992-1-1 8.7.3: l0 = α6·lb,rqd ≥ l0,min, the bar at
//!   fyd, α1…α5 = 1 (on the safe side), every bar lapped at one place
//!   (ρ1 = 100 %: α6 = (100/25)^0,5 = 2, held to its 1,5); bond good in
//!   a section up to 250 mm deep, the top bars of a deeper one "other"
//!   (Figure 8.2).
//! - Stirrup hooks by 8.5 Figure 8.5 (10φ, ≥ 70 mm for the 135° hooks).
//! - A ring beam: its 4 tie bars run on round it in stock bars 12 m
//!   long (moris.eu, "tyč rebrovaná 8 B500B L 12 m"), lapped; stirrups
//!   as a beam's, sl,max = 0,75·d, SK ≤ 400 mm (9.2.2(6), NA.2.86).
//! - Lengths in 50 mm steps (George 2026-12-08).

use crate::rclintel::{Checks, LintelCheck, Norm, RingCheck, T_ANCHOR};
use crate::statics::{value, Settings};
use creabim_core::fireparams::ParamTable;
use creabim_core::rebar::{self, Bar, BeamBars, Role, Shape};
use creabim_core::{ElementId, ElementKind, Model};

/// The length of a stock bar, m (moris.eu sells B500B bars 12 m long).
pub const STOCK_M: f64 = 12.0;

/// A section up to this deep has good bond everywhere, mm (STN EN
/// 1992-1-1 Figure 8.2 b).
const GOOD_BOND_H: f64 = 250.0;

/// The values the bar marks need besides the check's.
#[derive(Clone, Copy, Debug)]
pub struct RebarNorm {
    pub alpha6_max: f64,
    pub l0_min_a: f64,
    pub l0_min_phi: f64,
    pub l0_min_mm: f64,
    pub link_bend: f64,
    pub link_bend_min: f64,
    pub eta1_other: f64,
    pub gap_k1: f64,
    pub gap_k2: f64,
    pub gap_min: f64,
}

impl RebarNorm {
    pub fn of(tables: &[ParamTable]) -> Result<RebarNorm, Vec<String>> {
        let mut miss = vec![];
        let mut v = |id: &str, key: &str| -> f64 {
            value(tables, id, key, "value").unwrap_or_else(|| {
                miss.push(format!("{id}: {key} (value)"));
                f64::NAN
            })
        };
        let r = RebarNorm {
            alpha6_max: v(T_ANCHOR, "lap_alpha6_max"),
            l0_min_a: v(T_ANCHOR, "lap_l0_min_a"),
            l0_min_phi: v(T_ANCHOR, "lap_l0_min_phi"),
            l0_min_mm: v(T_ANCHOR, "lap_l0_min_mm"),
            link_bend: v(T_ANCHOR, "link_tail_bend"),
            link_bend_min: v(T_ANCHOR, "link_tail_bend_min"),
            eta1_other: v(crate::rclintel::T_DETAIL, "eta1_other"),
            gap_k1: v(crate::rclintel::T_NDP, "bar_gap_k1"),
            gap_k2: v(crate::rclintel::T_NDP, "bar_gap_k2"),
            gap_min: v(crate::rclintel::T_NDP, "bar_gap_min"),
        };
        if miss.is_empty() {
            Ok(r)
        } else {
            Err(miss)
        }
    }

    /// The lap of a bar φ mm (8.7.3), mm, in 10 mm steps up.
    pub fn lap(&self, n: &Norm, phi: f64, good_bond: bool) -> f64 {
        let fbd = n.bond(phi, if good_bond { n.eta1 } else { self.eta1_other });
        let lb_rqd = phi / 4.0 * n.fyd / fbd;
        let alpha6 = (100.0_f64 / 25.0).sqrt().min(self.alpha6_max);
        let l0 = (alpha6 * lb_rqd)
            .max(self.l0_min_a * alpha6 * lb_rqd)
            .max(self.l0_min_phi * phi)
            .max(self.l0_min_mm);
        (l0 / 10.0 - 1e-9).ceil() * 10.0
    }

    /// Whether the bars `phis` of one layer fit side by side inside the
    /// stirrups `phi_w` of a section `width` mm wide with their clear
    /// spacing (8.2(2)): what does not fit, in words.
    fn row_gap(
        &self,
        what: &str,
        phis: &[f64],
        width: f64,
        cover: f64,
        phi_w: f64,
        dg: f64,
    ) -> Option<String> {
        if phis.len() < 2 {
            return None;
        }
        let most = phis.iter().copied().fold(0.0, f64::max);
        let need = (self.gap_k1 * most).max(dg + self.gap_k2).max(self.gap_min);
        let room = width - 2.0 * (cover + phi_w);
        let gap = (room - phis.iter().sum::<f64>()) / (phis.len() - 1) as f64;
        (gap < need - 1e-6).then(|| {
            format!(
                "{what}: svetlá medzera prútov {:.0} mm < {:.0} mm (8.2(2))",
                gap.max(0.0),
                need
            )
        })
    }

    /// [`RebarNorm::row_gap`] of a beam's bottom and top bars as typed.
    fn beam_gaps(&self, bars: &[Bar], width: f64, cover: f64, dg: f64) -> Vec<String> {
        let phi_w = stirrup_phi(bars);
        [(Role::Bottom, "dolná výstuž"), (Role::Top, "horná výstuž")]
            .into_iter()
            .filter_map(|(role, what)| {
                self.row_gap(what, &phis_of(bars, &[role]), width, cover, phi_w, dg)
            })
            .collect()
    }

    fn hook(&self, phi: f64) -> f64 {
        rebar::stirrup_hook(phi, self.link_bend, self.link_bend_min)
    }
}

/// The diameters of the bars with one of `roles`, one for each bar.
fn phis_of(bars: &[Bar], roles: &[Role]) -> Vec<f64> {
    bars.iter()
        .filter(|b| roles.contains(&b.role))
        .flat_map(|b| std::iter::repeat_n(b.phi, b.count))
        .collect()
}

fn stirrup_phi(bars: &[Bar]) -> f64 {
    bars.iter()
        .filter(|b| b.role == Role::Stirrups)
        .map(|b| b.phi)
        .fold(0.0, f64::max)
}

/// The least mandrel by the bar's own sake, mm (tab. 8.1N).
fn mandrel_min(phi: f64) -> f64 {
    if phi <= 16.0 {
        4.0 * phi
    } else {
        7.0 * phi
    }
}

/// A 90° hook's outer height, mm, up to 10 mm: the bar, half the least
/// mandrel and the straight 5φ after the bend (Figure 8.1 b).
fn end_hook(phi: f64) -> f64 {
    ((phi + mandrel_min(phi) / 2.0 + 5.0 * phi) / 10.0 - 1e-9).ceil() * 10.0
}

/// The mandrel of a ring beam's L corner bars, mm, up to 10 mm: they run
/// on past the bend by a whole lap near the face, so the concrete inside
/// the bend decides (8.1): Fbt·(1/ab + 1/(2φ))/fcd with the tie's force
/// shared by the ring's bars and ab the cover to the bar and φ/2; fcd no
/// higher than that of C55/67. None without corner bars.
fn corner_mandrel(fck: f64, fcd: f64, f_tie: f64, bars: &[Bar], cover: f64) -> Option<(f64, f64)> {
    let along: usize = bars
        .iter()
        .filter(|b| matches!(b.shape, Shape::Run { .. }))
        .map(|b| b.count)
        .sum();
    let phi = bars
        .iter()
        .filter(|b| b.role == Role::Corner && b.count > 0)
        .map(|b| b.phi)
        .reduce(f64::max)?;
    let ab = cover + stirrup_phi(bars) + phi / 2.0;
    let fcd = fcd * (55.0 / fck).min(1.0);
    let force = f_tie * 1000.0 / along.max(1) as f64;
    let d = force * (1.0 / ab + 1.0 / (2.0 * phi)) / fcd;
    Some((phi, (d.max(mandrel_min(phi)) / 10.0 - 1e-9).ceil() * 10.0))
}

/// A lintel's bar marks from its check: `length_m` its whole length,
/// `in_ring` whether it merges with a ring beam.
pub fn lintel_bars(
    n: &Norm,
    r: &RebarNorm,
    c: &LintelCheck,
    length_m: f64,
    in_ring: bool,
) -> Vec<Bar> {
    let h = c.h * 1000.0;
    let top_extend = if in_ring {
        r.lap(n, c.top.1, h <= GOOD_BOND_H)
    } else {
        0.0
    };
    let mut out = rebar::beam_bars(&BeamBars {
        length_m,
        width: c.b * 1000.0,
        depth: h,
        cover: c.cnom,
        bottom: c.bottom,
        top: c.top,
        sides: c.skin,
        stirrups: (c.stirrups.0, c.stirrup_mid, c.stirrups.2),
        hook: r.hook(c.stirrups.0),
        top_extend,
        zones: c.zones.clone(),
    });
    if c.bottom_hook {
        for bar in out.iter_mut().filter(|b| b.role == Role::Bottom) {
            if let Shape::Straight { length } = bar.shape {
                bar.shape = Shape::Hooked {
                    length,
                    hook: end_hook(bar.phi),
                };
            }
        }
    }
    out
}

/// The cover to a ring beam's stirrups, mm.
fn ring_cover(n: &Norm, s: &Settings) -> f64 {
    s.stirrup.max(n.cmin_dur).max(10.0) + n.dc_dev
}

/// A ring beam's bar marks: its tie bars run round it, lapped, and
/// stirrups as a beam's.
pub fn ring_bars(n: &Norm, r: &RebarNorm, ring: &RingCheck, s: &Settings) -> Vec<Bar> {
    let (bm, hm) = (ring.b * 1000.0, ring.h * 1000.0);
    let phi_w = s.stirrup;
    let c_w = ring_cover(n, s);
    let (count, phi) = ring.bars;
    let lap = r.lap(n, phi, hm <= GOOD_BOND_H);
    let half = count / 2;
    let mut out = vec![
        rebar::run_bars(Role::Bottom, count - half, phi, ring.length, lap, STOCK_M),
        rebar::run_bars(Role::Top, half, phi, ring.length, lap, STOCK_M),
    ];
    let d = hm - c_w - phi_w - phi / 2.0;
    let s_l = (n.sl_max * d).min(n.sl_max_mm);
    let spacing = ((s_l / 25.0 + 1e-9).floor() * 25.0).max(25.0);
    let mut st = rebar::beam_bars(&BeamBars {
        length_m: ring.length,
        width: bm,
        depth: hm,
        cover: c_w,
        bottom: (0, phi),
        top: (0, phi),
        sides: (0, 0.0),
        stirrups: (phi_w, spacing, 2),
        hook: r.hook(phi_w),
        top_extend: 0.0,
        zones: vec![],
    });
    out.append(&mut st);
    out
}

/// One element's bar marks and what came of them.
#[derive(Clone, Debug)]
pub struct ElementBars {
    pub id: ElementId,
    pub name: String,
    pub bars: Vec<Bar>,
    /// Typed by hand (else designed).
    pub manual: bool,
    /// Where hand-typed bars give less than the check needs.
    pub short: Vec<String>,
    /// A ring beam's laps by bar diameter (φ, lap mm), for its position
    /// run round in stock bars as a whole.
    pub laps: Vec<(f64, f64)>,
    /// A ring beam's corner bars' φ and least mandrel, mm (8.3(3)).
    pub mandrel: Option<(f64, f64)>,
    /// A rectangular column's bars on each face along b and along h
    /// (corners counted on both), for its section.
    pub along: Option<(usize, usize)>,
    /// A stair's cover to its bars, mm.
    pub cover: Option<f64>,
}

impl ElementBars {
    pub fn ok(&self) -> bool {
        self.short.is_empty()
    }
}

fn bars_area(bars: &[Bar], role: Role) -> f64 {
    bars.iter()
        .filter(|b| b.role == role)
        .map(|b| b.count as f64 * std::f64::consts::PI * b.phi * b.phi / 4.0)
        .sum()
}

/// Hand-typed bars against what the check needs.
fn shortfalls(
    bars: &[Bar],
    need_bottom: f64,
    need_top: f64,
    stirrups: Option<(f64, f64)>,
) -> Vec<String> {
    let mut out = vec![];
    let bottom = bars_area(bars, Role::Bottom);
    if bottom + 1e-6 < need_bottom {
        out.push(format!(
            "dolná výstuž As = {:.0} mm² < potrebná {:.0} mm²",
            bottom, need_bottom
        ));
    }
    let top = bars_area(bars, Role::Top);
    if top + 1e-6 < need_top {
        out.push(format!(
            "horná výstuž As = {:.0} mm² < potrebná {:.0} mm²",
            top, need_top
        ));
    }
    if let Some((phi, s)) = stirrups {
        match bars.iter().find(|b| b.role == Role::Stirrups) {
            None => out.push("strmene chýbajú".into()),
            Some(b) => {
                let asw = |p: f64, sp: f64| p * p / sp;
                let sp = b.spacing.unwrap_or(f64::INFINITY);
                if asw(b.phi, sp) + 1e-9 < asw(phi, s) || sp > s + 1e-9 && b.phi <= phi {
                    out.push(format!(
                        "strmene Ø{:.0} á {:.0} mm slabšie ako navrhnuté Ø{:.0} á {:.0} mm",
                        b.phi, sp, phi, s
                    ));
                }
            }
        }
    }
    out
}

/// Every cast lintel's and ring beam's bar marks: its own when typed by
/// hand, else the ones its check designs. Empty without a norm.
pub fn element_bars(
    model: &Model,
    checks: &Checks,
    tables: &[ParamTable],
    s: &Settings,
) -> Result<Vec<ElementBars>, Vec<String>> {
    let Some(n) = &checks.norm else {
        return Err(checks.missing.clone());
    };
    let r = RebarNorm::of(tables)?;
    let mut out = vec![];
    for (id, c) in &checks.lintels {
        let Ok(c) = c else { continue };
        let Some(e) = model.get(*id) else { continue };
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let designed = lintel_bars(
            n,
            &r,
            c,
            b.length(),
            creabim_core::masonry::lintel_in_ring(model, b),
        );
        out.push(own_or(e.id, &c.name, b.rebar.as_ref(), designed, |bars| {
            let mut short = shortfalls(
                bars,
                c.as_req.max(c.as_min),
                0.0,
                Some((c.stirrups.0, c.stirrups.1)),
            );
            short.extend(r.beam_gaps(bars, c.b * 1000.0, c.cnom, s.aggregate));
            let bent = |b: &Bar| b.role != Role::Bottom || matches!(b.shape, Shape::Hooked { .. });
            if c.bottom_hook && !bars.iter().all(bent) {
                short.push("dolné prúty sa v uložení zakotvia len s hákmi (8.4.4)".into());
            }
            short
        }));
    }
    let ring_beams: Vec<(ElementId, &creabim_core::members::Beam)> = checks
        .rings
        .iter()
        .filter_map(|c| match model.get(c.id).map(|e| &e.kind) {
            Some(ElementKind::Beam(b)) => Some((c.id, b)),
            _ => None,
        })
        .collect();
    for ring in &checks.rings {
        let Some(e) = model.get(ring.id) else {
            continue;
        };
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let mut designed = ring_bars(n, &r, ring, s);
        // its corners and junctions: L bars lapped with both arms' bars
        let corners = ring_corners(&ring_beams, ring.id);
        if corners > 0 {
            let (count, phi) = ring.bars;
            let leg = rebar::ceil50(r.lap(n, phi, ring.h * 1000.0 <= GOOD_BOND_H));
            designed.push(Bar {
                role: Role::Corner,
                phi,
                shape: Shape::Angle { a: leg, b: leg },
                count: corners * count,
                spacing: None,
                zones: vec![],
                at: None,
            });
        }
        let good = ring.h * 1000.0 <= GOOD_BOND_H;
        let mut phis: Vec<f64> = designed
            .iter()
            .chain(b.rebar.iter().flat_map(|x| x.bars.iter()))
            .filter(|x| matches!(x.shape, Shape::Run { .. }))
            .map(|x| x.phi)
            .collect();
        phis.dedup();
        let laps = phis.iter().map(|p| (*p, r.lap(n, *p, good))).collect();
        let mut one = own_or(e.id, &ring.name, b.rebar.as_ref(), designed, |bars| {
            // the tie: all its bars together
            let all = bars_area(bars, Role::Bottom) + bars_area(bars, Role::Top);
            let mut short = vec![];
            if all + 1e-6 < ring.as_req {
                short.push(format!(
                    "výstuž venca As = {:.0} mm² < potrebná {:.0} mm² (9.10.2.2)",
                    all, ring.as_req
                ));
            }
            // half of its bars at the bottom, half at the top, the
            // thicker ones the worse half
            let mut phis = phis_of(bars, &[Role::Bottom, Role::Top]);
            phis.sort_by(|a, b| b.total_cmp(a));
            phis.truncate(phis.len().div_ceil(2));
            short.extend(r.row_gap(
                "výstuž venca",
                &phis,
                ring.b * 1000.0,
                ring_cover(n, s),
                stirrup_phi(bars),
                s.aggregate,
            ));
            short
        });
        one.mandrel = corner_mandrel(n.fck, n.fcd, ring.f_tie, &one.bars, ring_cover(n, s));
        one.laps = laps;
        out.push(one);
    }
    Ok(out)
}

/// The RC beams between supports (prievlaky) of the frame, their bars
/// from the frame's design ([`crate::rccolumn::check_beam`]: bottom bars
/// for the span, top bars for the supports, two-legged stirrups): as a
/// lintel's, straight inside the cover; at an end that runs into another
/// concrete beam (a ring beam, the beam over a column) its bottom and top
/// bars run on through it to its far face, less the cover. A
/// hand-typed reinforcement (Properties › Výstuž) goes before.
pub fn frame_beam_bars(
    model: &Model,
    tables: &[ParamTable],
    beams: &[crate::rccolumn::FrameBeam],
    s: &Settings,
) -> Vec<ElementBars> {
    let Ok(r) = RebarNorm::of(tables) else {
        return vec![];
    };
    let mut out = vec![];
    for fb in beams {
        let Some(Ok(c)) = &fb.check else { continue };
        let Some(e) = model.get(fb.id) else { continue };
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let (bm, hm) = (c.b * 1000.0, c.h * 1000.0);
        let mut designed = rebar::beam_bars(&BeamBars {
            length_m: b.length(),
            width: bm,
            depth: hm,
            cover: c.cnom,
            bottom: c.bottom,
            top: c.top,
            sides: (0, 0.0),
            stirrups: (c.stirrups.0, c.stirrups.1, 2),
            hook: r.hook(c.stirrups.0),
            top_extend: 0.0,
            zones: vec![],
        });
        let len = b.length();
        let on: f64 = if len > 1e-6 {
            let d = (b.end - b.start) / len;
            [(b.start, -d), (b.end, d)]
                .iter()
                .filter_map(|(p, out)| through(model, e.id, b.level, *p, *out))
                .map(|m| m * 1000.0)
                .sum()
        } else {
            0.0
        };
        if on > 0.0 {
            for bar in &mut designed {
                if matches!(bar.role, Role::Bottom | Role::Top) {
                    bar.shape = Shape::Straight {
                        length: rebar::floor50(len * 1000.0 - 2.0 * c.cnom + on),
                    };
                }
            }
        }
        let need = |role: Role| bars_area(&designed, role);
        let (nb, nt) = (need(Role::Bottom), need(Role::Top));
        out.push(own_or(e.id, &fb.name, b.rebar.as_ref(), designed, |bars| {
            let mut short = shortfalls(bars, nb, nt, Some(c.stirrups));
            short.extend(r.beam_gaps(bars, bm, c.cnom, s.aggregate));
            short
        }));
    }
    out
}

/// The footing a column stands on, as its starter bars reach it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootingUnder {
    /// From the column's foot down to the footing's top, m: 0 on a pad
    /// or strip right under it, the plinth's height when the column
    /// stands in a wall over its strip (George 2026-12-12: the starters
    /// then come out of the strip).
    pub gap: f64,
    /// The footing's own depth, m.
    pub depth: f64,
    /// Its width across, m.
    pub width: f64,
}

impl FootingUnder {
    /// From the column's foot down to the footing's underside, m.
    pub fn below(&self) -> f64 {
        self.gap + self.depth
    }
}

/// The footing under column `c`: a pad whose outline holds its point or
/// a strip whose width does, with its top at or below the column's foot
/// (the highest such one).
pub fn footing_under(model: &Model, c: &creabim_core::Column) -> Option<FootingUnder> {
    let (z0, _) = c.span(model);
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Footing(f) = &e.kind else {
                return None;
            };
            let top = f.top(model);
            if top > z0 + 0.05 {
                return None;
            }
            let width = if f.kind.at_point() {
                let o = f.pad_outline(model);
                let mut ins = false;
                for i in 0..o.len() {
                    let (a, b) = (o[i], o[(i + 1) % o.len()]);
                    if (a.y > c.position.y) != (b.y > c.position.y)
                        && c.position.x < (b.x - a.x) * (c.position.y - a.y) / (b.y - a.y) + a.x
                    {
                        ins = !ins;
                    }
                }
                ins.then_some(f.width.min(f.length))?
            } else {
                let (a, b) = f.line(model);
                let len = a.distance(b);
                if len < 1e-6 {
                    return None;
                }
                let d = (b - a) / len;
                let u = (c.position - a).dot(d);
                let v = (c.position - a).perp_dot(d).abs();
                (u >= -1e-3 && u <= len + 1e-3 && v <= f.width / 2.0 + 1e-3).then_some(f.width)?
            };
            Some(FootingUnder {
                gap: (z0 - top).max(0.0),
                depth: f.thickness,
                width,
            })
        })
        .min_by(|a, b| a.gap.total_cmp(&b.gap))
}

/// The table of the column's own detailing values.
const T_COLUMN: &str = "stat_concrete_column";

/// The links over the lap of a column's bars φ with its starters `lap` mm
/// long, where the bars are thicker than `lap_phi` (9.5.3(4) ii): at the
/// ends' spacing `s_end`; from φ 20 also so close that their legs `phw`
/// along one face make one lapped bar's area (8.7.4.1(3)); on 4φ past
/// the lap (8.7.4.2), in whole spaces.
fn lap_zone(phi: f64, phw: f64, lap: f64, s_end: f64, lap_phi: f64) -> Option<rebar::Zone> {
    if phi <= lap_phi {
        return None;
    }
    let mut spacing = s_end;
    if phi >= 20.0 - 1e-9 {
        let by_area = lap * (phw / phi).powi(2);
        spacing = spacing.min(((by_area / 25.0 + 1e-9).floor() * 25.0).max(25.0));
    }
    let length = ((lap + 4.0 * phi) / spacing - 1e-9).ceil() * spacing;
    Some(rebar::Zone {
        length,
        spacing,
        at: rebar::ZoneAt::Start,
    })
}

/// The RC columns' bar marks from their checks ([`crate::rccolumn`]):
/// the longitudinal bars from the foot up to the top less the cover to
/// them, bent over into the beam at the top; starter bars (čakačky) from
/// the footing's underside less its cover (4.4.1.3(4) k1, on blinding),
/// lapped with them above the foot by l0 (8.7.3), bent at the bottom;
/// the legs of the bends as the office's sample (vystuzeZBprvkov.dxf,
/// "ØR16/3550", "ØR16/1850": 200 mm), from the table; closed links at
/// the check's spacing, closer by 9.5.3(4) within the larger size of
/// the section at each end. Rectangular columns only.
pub fn column_bars(
    model: &Model,
    n: &Norm,
    tables: &[ParamTable],
    cols: &[(ElementId, Result<crate::rccolumn::ColumnCheck, String>)],
) -> Result<Vec<ElementBars>, Vec<String>> {
    let r = RebarNorm::of(tables)?;
    let mut miss = vec![];
    let mut v = |key: &str| {
        value(tables, T_COLUMN, key, "value").unwrap_or_else(|| {
            miss.push(format!("{T_COLUMN}: {key} (value)"));
            f64::NAN
        })
    };
    let ground = v("ground_cover");
    let leg = v("bar_bend_leg");
    let lap_phi = v("lap_phi");
    let link_ratio = v("link_phi_ratio");
    if !miss.is_empty() {
        return Err(miss);
    }
    let mut out = vec![];
    for (id, chk) in cols {
        let chk = match chk {
            Ok(c) => c,
            Err(why) => {
                // bars typed by hand stay on the drawing and in the weight
                if let Some((e, r)) = model.get(*id).and_then(|e| match &e.kind {
                    ElementKind::Column(c) => Some((e, c.rebar.as_ref()?)),
                    _ => None,
                }) {
                    out.push(own_or(*id, &e.name, Some(r), vec![], |_| vec![why.clone()]));
                }
                continue;
            }
        };
        let crate::rccolumn::Shape::Rect { b, h } = chk.shape else {
            continue;
        };
        let Some(e) = model.get(*id) else { continue };
        let ElementKind::Column(c) = &e.kind else {
            continue;
        };
        let (z0, z1) = c.span(model);
        let height = (z1 - z0) * 1000.0;
        let cw = chk.cnom;
        let (phw, s_mid, s_end) = chk.links;
        let phi = chk.layout.phi;
        let count = chk.layout.n;
        let mut bars = vec![Bar {
            role: Role::Vertical,
            phi,
            shape: Shape::Angle {
                a: rebar::floor50(height - cw - phw),
                b: leg,
            },
            count,
            spacing: None,
            zones: vec![],
            at: None,
        }];
        let end = |at: rebar::ZoneAt| rebar::Zone {
            length: chk.end_zone * 1000.0,
            spacing: s_end,
            at,
        };
        let mut zones = if s_end < s_mid - 1e-6 {
            vec![end(rebar::ZoneAt::Both)]
        } else {
            vec![]
        };
        if let Some(f) = footing_under(model, c) {
            let lap = r.lap(n, phi, true);
            // thicker bars: the links closer over the whole lap above the
            // foot and one past it (9.5.3(4) ii, 8.7.4.2)
            if let Some(z) = lap_zone(phi, phw, lap, s_end, lap_phi) {
                let z = rebar::Zone {
                    length: z.length.max(chk.end_zone * 1000.0),
                    ..z
                };
                zones = vec![z, end(rebar::ZoneAt::End)];
            }
            bars.push(Bar {
                role: Role::Starters,
                phi,
                shape: Shape::Angle {
                    a: rebar::ceil50(f.below() * 1000.0 - ground - phw + lap),
                    b: leg,
                },
                count,
                spacing: None,
                zones: vec![],
                at: None,
            });
        }
        bars.extend(rebar::beam_bars(&BeamBars {
            length_m: height / 1000.0,
            width: b,
            depth: h,
            cover: cw,
            bottom: (0, phi),
            top: (0, phi),
            sides: (0, 0.0),
            stirrups: (phw, s_mid, 2),
            hook: r.hook(phw),
            top_extend: 0.0,
            zones,
        }));
        let mut one = own_or(e.id, &chk.name, c.rebar.as_ref(), bars, |bars| {
            // the upright bars were checked as typed (N–M, As,min)
            let mut short: Vec<String> = chk
                .items
                .iter()
                .filter(|i| i.2 > 1.0 + 1e-9)
                .map(|i| format!("{}: {}", i.0, i.1))
                .collect();
            if !bars.iter().any(|b| b.role == Role::Vertical) {
                short.push("zvislá výstuž chýba".into());
            }
            // the links by the thickest of the upright bars
            let most = phis_of(bars, &[Role::Vertical])
                .into_iter()
                .fold(0.0, f64::max);
            let least = link_ratio * most;
            if stirrup_phi(bars) + 1e-6 < least {
                short.push(format!(
                    "strmene Ø{:.0} < {least:.1} mm (štvrtina najhrubšieho prúta, 9.5.3(1))",
                    stirrup_phi(bars)
                ));
            }
            short.extend(shortfalls(bars, 0.0, 0.0, Some((phw, s_mid))));
            short
        });
        one.along = Some(chk.layout.along);
        out.push(one);
    }
    Ok(out)
}

/// How far past a beam's face an end still counts as running into
/// another beam, m: the boards laid in its formwork (RD Baláž: XPS 50
/// mm) lie between.
const FORMWORK_REACH: f64 = 0.1;

/// Where point `p`, an end of beam `me` on `level` going on in direction
/// `out`, lies in another concrete beam (a ring beam, an RC beam or a
/// cast lintel): how far on from `p` that beam's far face is, m.
fn through(
    model: &Model,
    me: ElementId,
    level: ElementId,
    p: glam::DVec2,
    out: glam::DVec2,
) -> Option<f64> {
    model
        .iter()
        .filter_map(|e| {
            if e.id == me {
                return None;
            }
            let ElementKind::Beam(o) = &e.kind else {
                return None;
            };
            if o.level != level
                || o.piece.is_some()
                || !(creabim_core::structural::is_ring_beam(e)
                    || creabim_core::structural::is_rc_beam(model, e)
                    || o.lintel.as_ref().is_some_and(|l| l.cast.is_some()))
            {
                return None;
            }
            let len = o.length();
            if len < 1e-6 {
                return None;
            }
            let d = (o.end - o.start) / len;
            let n = d.perp();
            let u = (p - o.start).dot(d);
            let t = (p - o.start).dot(n);
            let across = out.dot(n);
            if u < -1e-3 || u > len + 1e-3 || across.abs() < 0.2 {
                return None;
            }
            if t.abs() > o.width / 2.0 + FORMWORK_REACH {
                return None;
            }
            // its far face, on the side `out` goes to
            let far = o.width / 2.0 * across.signum();
            let reach = (far - t) / across;
            (reach > 1e-3).then_some(reach)
        })
        .reduce(f64::max)
}

/// How many corners and junctions of the ring beams `rings` take the
/// ring beam `id`'s L bars: each of its ends that meets another ring
/// beam of its storey at an angle; a corner (two ends meeting) goes to
/// the first of the two, a junction (an end on another's side) to the
/// one ending there.
pub fn ring_corners(rings: &[(ElementId, &creabim_core::members::Beam)], id: ElementId) -> usize {
    let Some(me) = rings.iter().position(|r| r.0 == id) else {
        return 0;
    };
    let b = rings[me].1;
    let u = (b.end - b.start).normalize_or_zero();
    let mut n = 0;
    for p in [b.start, b.end] {
        for (i, (_, o)) in rings.iter().enumerate() {
            if i == me || o.level != b.level {
                continue;
            }
            let v = (o.end - o.start).normalize_or_zero();
            // at an angle, not running on straight
            if u.perp_dot(v).abs() < 0.5 {
                continue;
            }
            let tol = b.width.max(o.width);
            let len = o.start.distance(o.end);
            let t = (p - o.start).dot(v).clamp(0.0, len);
            if (o.start + v * t).distance(p) > tol {
                continue;
            }
            let at_end = p.distance(o.start).min(p.distance(o.end)) <= tol;
            if !at_end || me < i {
                n += 1;
            }
        }
    }
    n
}

pub(crate) fn own_or(
    id: ElementId,
    name: &str,
    own: Option<&rebar::Reinforcement>,
    designed: Vec<Bar>,
    check: impl Fn(&[Bar]) -> Vec<String>,
) -> ElementBars {
    match own {
        Some(r) => ElementBars {
            id,
            name: name.into(),
            short: check(&r.bars),
            bars: r.bars.clone(),
            manual: true,
            laps: vec![],
            mandrel: None,
            along: None,
            cover: None,
        },
        None => ElementBars {
            id,
            name: name.into(),
            bars: designed,
            manual: false,
            short: vec![],
            laps: vec![],
            mandrel: None,
            along: None,
            cover: None,
        },
    }
}

/// The drawing's text of a mark with its role and the element's word:
/// "ØR12/4900 ks=2 (HORNÁ VÝSTUŽ PREKLADU)".
pub fn mark_text(b: &Bar, element_word: &str) -> String {
    format!("{} ({} {})", b.text(), b.role.words(), element_word)
}

/// The shape words a list shows: "priamy 4900 mm", "strmeň 190 × 260,
/// háčiky 100 mm", "priebežný, z tyčí 12 m".
pub fn shape_text(b: &Bar) -> String {
    match b.shape {
        Shape::Straight { length } => format!("priamy {length:.0} mm"),
        Shape::Stirrup {
            width,
            height,
            hook,
        } => format!("strmeň {width:.0} × {height:.0} mm, háčiky {hook:.0} mm"),
        Shape::Run { .. } => format!("priebežný, z tyčí {STOCK_M:.0} m"),
        Shape::Angle { a, b } => format!("L {a:.0} × {b:.0} mm"),
        Shape::Bent { legs, .. } => {
            let l: Vec<String> = legs
                .iter()
                .filter(|l| **l > 0.0)
                .map(|l| format!("{l:.0}"))
                .collect();
            format!("ohýbaný {} mm", l.join(" + "))
        }
        Shape::Hooked { length, hook } => {
            format!("priamy {length:.0} mm, konce ohnuté hore o {hook:.0} mm")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rn() -> RebarNorm {
        RebarNorm {
            alpha6_max: 1.5,
            l0_min_a: 0.3,
            l0_min_phi: 15.0,
            l0_min_mm: 200.0,
            link_bend: 10.0,
            link_bend_min: 70.0,
            eta1_other: 0.7,
            gap_k1: 1.5,
            gap_k2: 5.0,
            gap_min: 20.0,
        }
    }

    #[test]
    fn bars_typed_too_close_are_named() {
        // 250 − 2·(25 + 8) = 184: 6Ø12 leave (184 − 72)/5 = 22,4 ≥ 21 mm,
        // 7Ø12 (184 − 84)/6 = 16,7
        let r = rn();
        let gap = |n: usize| r.row_gap("x", &vec![12.0; n], 250.0, 25.0, 8.0, 16.0);
        assert!(gap(6).is_none());
        assert!(gap(7).unwrap().contains("17 mm < 21 mm"));
    }

    #[test]
    fn a_columns_lap_takes_closer_links() {
        assert!(lap_zone(14.0, 8.0, 1000.0, 125.0, 14.0).is_none());
        // 1160 + 64 = 1224 → 10 spaces of 125
        let z = lap_zone(16.0, 8.0, 1160.0, 125.0, 14.0).unwrap();
        assert_eq!((z.length, z.spacing), (1250.0, 125.0));
        // φ 32: 2320·(8/32)² = 145 → 125
        let z = lap_zone(32.0, 8.0, 2320.0, 175.0, 14.0).unwrap();
        assert_eq!(z.spacing, 125.0);
    }

    /// C20/25 (fcd 13,33): 4Ø8 share 70 kN, ab = 25 + 8 + 4 = 37 mm:
    /// 17 500·(1/37 + 1/16)/13,33 = 117,5 → 120 mm; without force 4φ.
    #[test]
    fn a_rings_corner_bars_bend_round_a_wider_mandrel() {
        let bar = |role, shape, count| Bar {
            role,
            phi: 8.0,
            shape,
            count,
            spacing: None,
            zones: vec![],
            at: None,
        };
        let bars = [
            bar(
                Role::Bottom,
                Shape::Run {
                    metres: 40.0,
                    lap: 580.0,
                },
                4,
            ),
            bar(Role::Corner, Shape::Angle { a: 600.0, b: 600.0 }, 16),
            bar(
                Role::Stirrups,
                Shape::Stirrup {
                    width: 200.0,
                    height: 200.0,
                    hook: 100.0,
                },
                100,
            ),
        ];
        let d = |force| corner_mandrel(20.0, 20.0 / 1.5, force, &bars, 25.0);
        assert_eq!(d(70.0), Some((8.0, 120.0)));
        assert_eq!(d(0.0), Some((8.0, 40.0)));
        assert_eq!(corner_mandrel(20.0, 13.3, 70.0, &bars[..1], 25.0), None);
    }

    #[test]
    fn hooks_stand_up_by_bend_and_tail() {
        // Ø12: 12 + 24 + 60 = 96; Ø20: 20 + 70 + 100
        assert_eq!((end_hook(12.0), end_hook(20.0)), (100.0, 190.0));
    }

    #[test]
    fn hand_typed_bars_short_of_the_check_are_named() {
        let bars = vec![Bar {
            role: Role::Bottom,
            phi: 10.0,
            shape: Shape::Straight { length: 3000.0 },
            count: 2,
            spacing: None,
            zones: vec![],
            at: None,
        }];
        let s = shortfalls(&bars, 300.0, 0.0, Some((8.0, 150.0)));
        assert_eq!(s.len(), 2, "{s:?}");
        assert!(s[0].contains("157"));
        assert!(s[1].contains("strmene"));
    }

    #[test]
    fn a_ring_round_a_house_has_four_corners_and_a_junction() {
        use creabim_core::members::Beam;
        use glam::DVec2;
        let lv = ElementId::new();
        let beam = |a: (f64, f64), b: (f64, f64)| {
            let mut x = Beam::new(lv, DVec2::new(a.0, a.1), DVec2::new(b.0, b.1));
            x.width = 0.25;
            x
        };
        let beams = [
            beam((0.0, 0.0), (10.0, 0.0)),
            beam((10.0, 0.0), (10.0, 8.0)),
            beam((10.0, 8.0), (0.0, 8.0)),
            beam((0.0, 8.0), (0.0, 0.0)),
            // an inner wall's ring beam from side to side
            beam((5.0, 0.0), (5.0, 8.0)),
        ];
        let ids: Vec<ElementId> = beams.iter().map(|_| ElementId::new()).collect();
        let rings: Vec<(ElementId, &Beam)> = ids.iter().copied().zip(beams.iter()).collect();
        let all: Vec<usize> = ids.iter().map(|id| ring_corners(&rings, *id)).collect();
        // 4 corners once each, the inner one's two junctions its own
        assert_eq!(all[..4].iter().sum::<usize>(), 4, "{all:?}");
        assert_eq!(all[4], 2);
    }

    #[test]
    fn the_hook_of_an_r8_stirrup_is_80() {
        assert_eq!(rn().hook(8.0), 80.0);
        assert_eq!(rn().hook(6.0), 70.0);
    }

    /// George 2026-12-12: a column standing in a wall on the plinth over
    /// its strip gets its starters out of the strip, from under the
    /// plinth; a pad right under a column has no gap.
    #[test]
    fn a_column_over_a_plinth_finds_the_strip_under_it() {
        use creabim_core::members::Profile;
        use creabim_core::{Column, Element, Footing, Level, Transaction};
        use glam::DVec2;
        let mut m = Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = lv.id;
        let mut c = Column::new(
            l,
            DVec2::new(2.0, 0.0),
            Profile::Rectangle {
                width: 0.25,
                depth: 0.25,
            },
        );
        c.base_offset = -0.195;
        let ce = Element::new("Stĺp", ElementKind::Column(c.clone()));
        let mut strip = Footing::strip(l, DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0));
        strip.below = 0.6;
        strip.thickness = 0.7;
        let mut far = Footing::pad(l, DVec2::new(4.0, 0.0));
        far.below = 0.3;
        let tx = Transaction::new("t")
            .insert(lv)
            .insert(ce)
            .insert(Element::new("Pás", ElementKind::Footing(strip)))
            .insert(Element::new("Pätka", ElementKind::Footing(far)));
        tx.apply(&mut m).unwrap();
        let f = footing_under(&m, &c).expect("the strip");
        assert!((f.gap - 0.405).abs() < 1e-9, "{f:?}");
        assert!((f.below() - 1.105).abs() < 1e-9, "{f:?}");
        assert!((f.width - creabim_core::footing::STRIP_WIDTH).abs() < 1e-9);
        // a pad with its top at the foot: no gap
        let mut on = Column::new(
            l,
            DVec2::new(4.0, 0.0),
            Profile::Rectangle {
                width: 0.25,
                depth: 0.25,
            },
        );
        on.base_offset = -0.3;
        let f = footing_under(&m, &on).expect("the pad");
        assert!(f.gap.abs() < 1e-9 && (f.depth - 0.4).abs() < 1e-9, "{f:?}");
    }
}
