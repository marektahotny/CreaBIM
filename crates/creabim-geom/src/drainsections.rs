//! The developed sections of the foul drainage (rozvinuté rezy
//! kanalizácie), as the office's ZTI sheet "Rezy kanalizácie" (ZTI.005):
//! a section for every stack (K1, K2…), its pipes unrolled into the
//! plane of the drawing, so each connecting pipe is drawn at its true
//! length and its true height. The stack is a solid line, the pipes into
//! it dashed, each with its outside diameter and an arrow the way it
//! drains; the fittings where they meet are written as their maker's
//! (`110/50-87°`, `R 110/50`), the fixtures drawn in their elevation with
//! their marks, the storeys' levels across with their heights, and under
//! the stack its mark with the waste water flow Qww of the calculation
//! (STN EN 12056-2, system I) and the capacity of the stack Qmax by its
//! DN (STN EN 12056-2, table 11). Drawn on paper (1 unit = 1 mm) at
//! [`SCALE`].

use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::mep::{systems, Pipe, SystemKind};
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, Model};
use creabim_services::network::{Network, NodeId, NodeKind};
use creabim_services::{fittings, model as netmodel, sanitary, Settings};
use glam::{DVec2, DVec3};

/// The scale the sections are drawn at, as the office's sheet: 1:50.
pub const SCALE: f64 = 50.0;
/// Paper millimetres a metre of the model takes.
const K: f64 = 1000.0 / SCALE;
const HEAD: f64 = 3.2;
const TEXT: f64 = 2.2;
const SMALL: f64 = 1.8;
/// The widest row of sections before the next row starts, mm.
const ROW_WIDTH: f64 = 400.0;
/// Room left of a section for its levels' heights, and right of it, mm.
const LEFT: f64 = 16.0;
const RIGHT: f64 = 8.0;
/// A pipe shorter than this gets no size and no arrow, m.
const SHORT: f64 = 0.25;
/// How near a point must be to a pipe's end to be at it, m.
const NEAR: f64 = 0.03;

/// A pipe of a section, unrolled: its ends in the section (developed
/// length along, height), downstream end first.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidPipe {
    pub pipe: ElementId,
    pub a: DVec2,
    pub b: DVec2,
    /// Where its ends are in the model.
    pub a3: DVec3,
    pub b3: DVec3,
    /// Part of the stack itself.
    pub stack: bool,
    pub outer_mm: f64,
    /// Insulated: its size is written with an `i` after it.
    pub insulated: bool,
    pub rgb: [f32; 3],
}

/// One stack's developed section, in metres: along the drawing, and
/// height above ±0,000.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// K1, K2… as the plans mark the stack.
    pub mark: String,
    pub pipes: Vec<LaidPipe>,
    /// The fixtures draining into it and where their connection is laid.
    pub fixtures: Vec<(ElementId, DVec2)>,
    /// Each fixture's connection in the model and the way in plan its
    /// pipe runs out along the drawing (unit; none where it has none):
    /// a fixture is drawn as it stands along its pipe, so fixtures apart
    /// in plan stay apart in the section.
    pub fixture_ways: Vec<(DVec3, Option<DVec2>)>,
    /// The stack's DN, its waste water flow Qww = K·√ΣDU (STN EN
    /// 12056-2 čl. 6.3.1), the largest DU draining down it (its capacity
    /// must take the larger of the two, čl. 6.3.4) and its capacity Qmax
    /// (tab. 11), l/s.
    pub dn: f64,
    pub qww: f64,
    pub max_du: f64,
    pub qmax: f64,
    /// The pipes its branch flows on into, left out of it: a fitting
    /// whose only missing arm is one of them is still written.
    pub out: Vec<ElementId>,
}

impl Section {
    /// Where a point of the model on one of its pipes is laid.
    pub fn lay(&self, p: DVec3) -> Option<DVec2> {
        self.pipes.iter().find_map(|q| {
            let d = q.b3 - q.a3;
            let l2 = d.length_squared();
            if l2 < 1e-12 {
                return (q.a3.distance(p) <= NEAR).then_some(q.a);
            }
            let t = ((p - q.a3).dot(d) / l2).clamp(0.0, 1.0);
            (q.a3.lerp(q.b3, t).distance(p) <= NEAR).then(|| q.a.lerp(q.b, t))
        })
    }

    fn extent(&self) -> (DVec2, DVec2) {
        let pts = self.pipes.iter().flat_map(|p| [p.a, p.b]);
        pts.fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(lo, hi), p| (lo.min(p), hi.max(p)),
        )
    }
}

fn rgb_of(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
    ]
}

/// The developed sections of every stack of the model's foul drainage,
/// in the order of their marks.
pub fn sections(model: &Model) -> Vec<Section> {
    let mut out = vec![];
    for sys in systems().iter().filter(|s| s.kind == SystemKind::Sanitary) {
        let settings = Settings::default();
        let Some(m) = netmodel::build(model, sys.code, &settings) else {
            continue;
        };
        let calc = sanitary::run(
            model,
            sys.code,
            &settings,
            &sanitary::DrainSettings::default(),
        );
        let net = &m.net;
        let n = net.nodes.len();
        let pipe_of = |i: usize| -> Option<(ElementId, &Pipe)> {
            let id = m.pipes[i]?;
            match &model.get(id)?.kind {
                ElementKind::Pipe(p) => Some((id, p)),
                _ => None,
            }
        };
        // the stack each upright pipe is of
        let mark: Vec<Option<String>> = (0..n)
            .map(|i| {
                let node = &net.nodes[i];
                if !node.is_pipe() || !node.is_vertical() {
                    return None;
                }
                crate::mep::stack_mark(model, pipe_of(i)?.1)
            })
            .collect();
        let mut marks: Vec<String> = mark.iter().flatten().cloned().collect();
        marks.sort_by_key(|s| {
            let d: String = s.chars().filter(char::is_ascii_digit).collect();
            (d.parse::<u64>().unwrap_or(u64::MAX), s.clone())
        });
        marks.dedup();
        let v3 = |p: [f64; 3]| DVec3::new(p[0], p[1], p[2]);
        let order = net.pre_order();
        let (mark_ix, owners) = owners(net, &mark, &marks);
        for (ki, k) in marks.iter().enumerate() {
            let k = k.clone();
            // each node's place along the drawing at its two ends, and
            // the side of the stack its branch is laid to (0: on it)
            let mut x: Vec<Option<(f64, f64)>> = vec![None; n];
            let mut side = vec![0.0f64; n];
            // how far each side's branches reach already, m: a new
            // branch goes to the side less taken, so they keep apart
            let mut reach = [0.0f64; 2];
            let mut sec = Section {
                mark: k.clone(),
                pipes: vec![],
                fixtures: vec![],
                fixture_ways: vec![],
                dn: 0.0,
                qww: 0.0,
                max_du: 0.0,
                qmax: 0.0,
                out: vec![],
            };
            // the stack's branch below its foot (George 2026-12-13)
            let walk = foot_branch(net, &owners, &mark_ix, ki);
            for &(i, at, s) in &walk.laid {
                x[i] = Some(at);
                side[i] = s;
            }
            sec.out = walk.out.iter().filter_map(|&i| m.pipes[i]).collect();
            let mut lowest: Option<(f64, usize)> = None;
            for &i in &order {
                let node = &net.nodes[i];
                let mine = mark[i].as_deref() == Some(k.as_str());
                if !mine && mark[i].is_none() && walk.laid.iter().any(|w| w.0 == i) {
                    // on the way down from its foot, laid already
                    let (a, b) = x[i].expect("laid");
                    let far = a.abs().max(b.abs());
                    if side[i] != 0.0 {
                        let k = usize::from(side[i] < 0.0);
                        reach[k] = reach[k].max(far);
                    }
                } else if mine {
                    x[i] = Some((0.0, 0.0));
                    let z = node.p1[2].min(node.p2[2]);
                    if lowest.is_none_or(|l| z < l.0) {
                        lowest = Some((z, i));
                    }
                } else {
                    // another stack's pipes are its own section's
                    if mark[i].is_some() {
                        continue;
                    }
                    let Some(p) = node.parent else {
                        continue;
                    };
                    let Some((_, from)) = x[p] else {
                        continue;
                    };
                    let mut s = side[p];
                    if node.is_pipe() {
                        let d = DVec2::new(node.p2[0] - node.p1[0], node.p2[1] - node.p1[1]);
                        let run = d.length();
                        if s == 0.0 {
                            s = if reach[1] < reach[0] { -1.0 } else { 1.0 };
                        }
                        x[i] = Some((from, from + s * run));
                    } else {
                        x[i] = Some((from, from));
                    }
                    side[i] = s;
                    let far = x[i].map_or(0.0, |(a, b)| a.abs().max(b.abs()));
                    // a fixture takes its width beside where it drains
                    let far = if node.kind == NodeKind::Fixture {
                        far + 0.45
                    } else {
                        far
                    };
                    let k = usize::from(s < 0.0);
                    if s != 0.0 {
                        reach[k] = reach[k].max(far);
                    }
                }
                let (xa, xb) = x[i].expect("just laid");
                if node.is_pipe() {
                    if let Some((id, p)) = pipe_of(i) {
                        sec.pipes.push(LaidPipe {
                            pipe: id,
                            a: DVec2::new(xa, node.p1[2]),
                            b: DVec2::new(xb, node.p2[2]),
                            a3: v3(node.p1),
                            b3: v3(node.p2),
                            stack: mine,
                            outer_mm: p.outer_mm,
                            insulated: p.insulation_mm > 0.0,
                            rgb: rgb_of(sys.color),
                        });
                    }
                } else if node.kind == NodeKind::Fixture {
                    if let Some(f) = m.fixtures[i] {
                        sec.fixtures.push((f, DVec2::new(xa, node.p1[2])));
                        // the nearest lying pipe up its way, as laid
                        let mut way = None;
                        let mut up = node.parent;
                        while let Some(j) = up {
                            let q = &net.nodes[j];
                            let d = DVec2::new(q.p2[0] - q.p1[0], q.p2[1] - q.p1[1]);
                            if q.is_pipe() && d.length() > 1e-3 && side[j] != 0.0 {
                                way = Some(d.normalize() * side[j]);
                                break;
                            }
                            up = q.parent;
                        }
                        sec.fixture_ways.push((v3(node.p1), way));
                    }
                }
            }
            if let Some((_, i)) = lowest {
                if let Some((id, p)) = pipe_of(i) {
                    sec.dn = sanitary::dn_of_inner(p.inner_mm);
                    sec.qmax = sanitary::stack_capacity(sec.dn, false);
                    let r = calc
                        .as_ref()
                        .and_then(|c| c.pipes.iter().find(|r| r.id == id));
                    sec.qww = r.map_or(0.0, |r| r.qww_ls);
                    sec.max_du = r.map_or(0.0, |r| r.max_du);
                }
            }
            out.push(sec);
        }
    }
    out
}

/// Which stacks drain through a node: none, one (its index in the
/// marks) or more.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Owner {
    None,
    One(usize),
    Many,
}

/// Every node's stack (its index in the marks) and its [`Owner`]: the
/// stacks upstream of it, itself included.
fn owners(
    net: &Network,
    mark: &[Option<String>],
    marks: &[String],
) -> (Vec<Option<usize>>, Vec<Owner>) {
    let ix: Vec<Option<usize>> = mark
        .iter()
        .map(|m| m.as_ref().and_then(|m| marks.iter().position(|k| k == m)))
        .collect();
    let mut own = vec![Owner::None; net.nodes.len()];
    for i in net.post_order() {
        let mut o = ix[i].map_or(Owner::None, Owner::One);
        for &c in &net.nodes[i].children {
            o = match (o, own[c]) {
                (a, Owner::None) => a,
                (Owner::None, b) => b,
                (Owner::One(a), Owner::One(b)) if a == b => Owner::One(a),
                _ => Owner::Many,
            };
        }
        own[i] = o;
    }
    (ix, own)
}

/// What a stack's section takes in below its foot: the nodes laid there
/// (where along the drawing at their two ends, and the side their
/// branches go to), and the pipes its branch flows on into, left out.
#[derive(Default)]
struct FootBranch {
    laid: Vec<(NodeId, (f64, f64), f64)>,
    out: Vec<NodeId>,
}

/// The branch of stack `k` below its foot (George 2026-12-13: K4 must
/// show the shower and the washbasin of its branch, as a rule): from the
/// foot down the collector to where another stack's water joins it,
/// with everything that drains into that piece and no stack of its own
/// (fixtures joined below the floor, their pipes and fittings). The
/// collector is unrolled straight under the stack: the pipe from the
/// foot to the first junction seen along its length (a point), what
/// comes to that junction from upstream laid to the left, the collector
/// on downstream to the right with whatever joins it there; nothing
/// past the last junction that takes some of it.
fn foot_branch(net: &Network, own: &[Owner], mark: &[Option<usize>], k: usize) -> FootBranch {
    let mut out = FootBranch::default();
    let n = net.nodes.len();
    // a node's subtree has a pipe or a fixture to draw
    let mut drawn = vec![false; n];
    for i in net.post_order() {
        let node = &net.nodes[i];
        drawn[i] = node.is_pipe() || node.kind == NodeKind::Fixture;
        for &c in &node.children {
            drawn[i] |= drawn[c];
        }
    }
    // its feet: its pipes standing on none of its own (a fitting
    // between two of its pieces is no foot: the lowest one is)
    let feet = (0..n)
        .filter(|&i| mark[i] == Some(k) && net.nodes[i].parent.is_none_or(|p| mark[p] != Some(k)));
    for foot in feet {
        // down from the foot while only this stack's water flows there:
        // each node and the branches joining it (none, one or more)
        let mut walk: Vec<(NodeId, Vec<NodeId>)> = vec![];
        let (mut prev, mut j) = (foot, net.nodes[foot].parent);
        let mut lowest = true;
        while let Some(at) = j {
            if own[at] != Owner::One(k) {
                break;
            }
            // more of the stack below: that is its foot
            if mark[at] == Some(k) {
                lowest = false;
                break;
            }
            let joins: Vec<NodeId> = net.nodes[at]
                .children
                .iter()
                .copied()
                .filter(|&c| c != prev && own[c] == Owner::None && drawn[c])
                .collect();
            walk.push((at, joins));
            prev = at;
            j = net.nodes[at].parent;
        }
        let Some(last) = walk
            .iter()
            .rposition(|w| !w.1.is_empty())
            .filter(|_| lowest)
        else {
            continue;
        };
        let first = walk.iter().position(|w| !w.1.is_empty()).unwrap_or(last);
        // the pipe the branch flows on into
        let mut after = walk
            .get(last + 1)
            .map(|w| w.0)
            .or(net.nodes[walk[last].0].parent);
        while let Some(a) = after {
            if net.nodes[a].is_pipe() {
                out.out.push(a);
                break;
            }
            after = net.nodes[a].parent;
        }
        let mut x = 0.0;
        for (w, (i, _)) in walk.iter().enumerate().take(last + 1) {
            let node = &net.nodes[*i];
            let run = if node.is_pipe() && w > first {
                DVec2::new(node.p2[0] - node.p1[0], node.p2[1] - node.p1[1]).length()
            } else {
                0.0
            };
            // the junction's upstream branches to the left, the
            // collector on to the right
            let s = match w.cmp(&first) {
                std::cmp::Ordering::Less => 0.0,
                std::cmp::Ordering::Equal => -1.0,
                std::cmp::Ordering::Greater => 1.0,
            };
            out.laid.push((*i, (x + run, x), s));
            x += run;
        }
    }
    out
}

/// A fixture drawn in its elevation: its parts' boxes (lower and upper
/// corners, m) and the height of its top.
type Outline = (ElementId, Vec<(DVec2, DVec2)>, f64);

/// A number with a decimal comma and `places` places.
fn num(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', ",")
}

/// A height as levels write it: `±0,000`, `+3,000`, `-1,300`.
fn height(z: f64) -> String {
    if z.abs() < 5e-4 {
        "±0,000".into()
    } else if z > 0.0 {
        format!("+{}", num(z, 3))
    } else {
        num(z, 3)
    }
}

/// A size or an angle as the drawings write it: whole, else to a tenth
/// with a decimal comma.
fn whole(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.1}").replace('.', ",")
    }
}

/// A socket's chevron (V) with its tip at `tip`, pointing the way `flow`
/// the water runs, as George's sample draws them at every fitting.
fn chevron(items: &mut Vec<PlanItem>, id: ElementId, tip: DVec2, flow: DVec2) {
    let n = flow.perp();
    for side in [1.0, -1.0] {
        items.push(PlanItem::Line {
            id,
            pen: Pen::Projection,
            a: tip,
            b: tip - flow * 1.2 + n * (0.9 * side),
        });
    }
}

/// The box a drawn item takes on paper: lower and upper corners.
fn bounds(it: &PlanItem) -> Option<(DVec2, DVec2)> {
    let pts = it.extent();
    let first = *pts.first()?;
    Some(
        pts.iter()
            .fold((first, first), |(lo, hi), p| (lo.min(*p), hi.max(*p))),
    )
}

/// Where a text starting at `at` clashes with no text written yet:
/// there, else the nearest free row below or above it.
fn free_spot(items: &[PlanItem], at: DVec2, text: &str, size: f64) -> DVec2 {
    let boxes: Vec<(DVec2, DVec2)> = items
        .iter()
        .filter(|it| matches!(it, PlanItem::Text { .. }))
        .filter_map(bounds)
        .collect();
    let clash = |q: DVec2| {
        let it = PlanItem::Text {
            id: ElementId::default(),
            at: q,
            text: text.to_string(),
            size,
            align: Anchor::Start,
            mm: 1.0,
            rgb: None,
            bold: false,
        };
        let Some((lo, hi)) = bounds(&it) else {
            return false;
        };
        let gap = size * 0.15;
        boxes.iter().any(|(l, h)| {
            lo.x < h.x + gap && l.x < hi.x + gap && lo.y < h.y + gap && l.y < hi.y + gap
        })
    };
    for k in 0..12 {
        let dy = size * 1.15 * f64::from((k + 1) / 2);
        let q = at + DVec2::new(0.0, if k % 2 == 1 { -dy } else { dy });
        if !clash(q) {
            return q;
        }
    }
    at
}

/// What the section writes at a drain's node, as George's sample ZTI.005
/// does: its branch by its sizes and angle (`110/50-87°`, of one size
/// `75/75/75-67°`), each reducer `R 110/50`, its elbows `2x75-45°`; each
/// with the arm it sits in (none: the branch at the node). The pieces
/// are the ones the node is put together from out of its maker's
/// catalogue, as the plans write them.
pub fn node_texts(n: &fittings::DrainNode) -> Vec<(Option<usize>, String)> {
    use fittings::FittingKind as F;
    let mut out: Vec<(Option<usize>, String)> = vec![];
    // the elbows alike in an arm counted: (arm, size, angle, how many)
    let mut elbows: Vec<(Option<usize>, f64, f64, usize)> = vec![];
    for x in &n.parts {
        let sizes = |d: &[f64]| d.iter().map(|d| whole(*d)).collect::<Vec<_>>().join("/");
        match x.kind {
            F::Branch | F::Tee | F::Cross => {
                let mut d = x.d.clone();
                if let [a, b] = d[..] {
                    if (a - b).abs() < 0.1 {
                        d.push(a);
                    }
                }
                let angle = x.angle.map_or(String::new(), |a| format!("-{}°", whole(a)));
                out.push((x.arm, format!("{}{angle}", sizes(&d))));
            }
            F::Reducer => out.push((x.arm, format!("R {}", sizes(&x.d)))),
            F::Elbow => {
                let d = x.d.first().copied().unwrap_or(0.0);
                let a = x.angle.unwrap_or(0.0);
                match elbows
                    .iter_mut()
                    .find(|e| e.0 == x.arm && (e.1 - d).abs() < 0.1 && (e.2 - a).abs() < 0.1)
                {
                    Some(e) => e.3 += 1,
                    None => elbows.push((x.arm, d, a, 1)),
                }
            }
            F::Transition | F::Plug => {}
        }
    }
    for (arm, d, a, k) in elbows {
        let k = if k > 1 {
            format!("{k}x")
        } else {
            String::new()
        };
        out.push((arm, format!("{k}{}-{}°", whole(d), whole(a))));
    }
    out
}

/// The drawing of the view `view`, named `title`.
pub fn drawing(view: ElementId, title: &str, model: &Model) -> PlanView {
    let mut items: Vec<PlanItem> = vec![];
    let green = Some(crate::mep::LABEL_GREEN);
    let text = |items: &mut Vec<PlanItem>,
                at: DVec2,
                t: &str,
                size: f64,
                align: Anchor,
                rgb: Option<[f32; 3]>| {
        items.push(PlanItem::Text {
            id: view,
            at,
            text: t.to_string(),
            size,
            align,
            mm: 1.0,
            rgb,
            bold: false,
        })
    };
    // the labels go where they were dragged
    let mut labels = crate::labels::Labels::of(model, view);
    let line = |items: &mut Vec<PlanItem>, a: DVec2, b: DVec2, pen: Pen| {
        items.push(PlanItem::Line {
            id: view,
            pen,
            a,
            b,
        })
    };
    let p = DVec2::new;
    items.push(PlanItem::Text {
        id: view,
        at: p(0.0, 6.0),
        text: title.to_uppercase(),
        size: HEAD + 0.8,
        align: Anchor::Start,
        mm: 1.0,
        rgb: None,
        bold: true,
    });
    let secs = sections(model);
    if secs.is_empty() {
        text(
            &mut items,
            p(0.0, -4.0),
            &tr("No foul drainage stack in the model yet."),
            TEXT,
            Anchor::Start,
            None,
        );
        return PlanView { items };
    }
    let levels: Vec<f64> = model.levels().map(|(_, l)| l.elevation).collect();
    // the heights every section spans: its levels and its pipes
    let (mut zlo, mut zhi) = (f64::MAX, f64::MIN);
    for s in &secs {
        let (lo, hi) = s.extent();
        zlo = zlo.min(lo.y);
        zhi = zhi.max(hi.y);
    }
    let levels: Vec<f64> = levels
        .into_iter()
        .filter(|z| *z >= zlo - 0.5 && *z <= zhi + 0.5)
        .collect();
    for z in &levels {
        zlo = zlo.min(*z);
        zhi = zhi.max(*z);
    }
    // every drain node's fittings, as its maker's catalogue makes it up
    let nodes = fittings::drain_nodes_over(model, 0.0);
    let marks: Vec<(ElementId, String)> = creabim_services::fixturespec::legend(model, None)
        .into_iter()
        .flat_map(|r| {
            let m = r.spec.mark.clone();
            r.fixtures.into_iter().map(move |f| (f, m.clone()))
        })
        .collect();
    // under the title, a row of sections after another
    let row_height = (zhi - zlo) * K + 40.0;
    let mut ox = 0.0;
    let mut top = -12.0;
    for s in &secs {
        let (lo, hi) = s.extent();
        // the fixtures widen it
        let (mut xlo, mut xhi) = (lo.x, hi.x);
        let outlines: Vec<Outline> = s
            .fixtures
            .iter()
            .filter_map(|(id, at)| {
                let e = model.get(*id)?;
                let ElementKind::Object(o) = &e.kind else {
                    return None;
                };
                let t = creabim_core::objects::type_of(model, e)?;
                let (blo, bhi) = t.bounds();
                let mid = (blo.x + bhi.x) / 2.0;
                let floor = model.level(o.level).map_or(0.0, |l| l.elevation) + o.offset;
                let k = s.fixtures.iter().position(|f| f.0 == *id)?;
                let (conn, way) = s
                    .fixture_ways
                    .get(k)
                    .copied()
                    .unwrap_or((DVec3::ZERO, None));
                // where a point of it falls along the drawing: as it
                // stands along its pipe, else across its width
                let (sin, cos) = o.rotation.to_radians().sin_cos();
                let along = |v: DVec3| match way {
                    Some(u) => {
                        let w =
                            o.position + DVec2::new(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
                        at.x + (w - conn.truncate()).dot(u)
                    }
                    None => at.x + v.x - mid,
                };
                let boxes: Vec<(DVec2, DVec2)> = t
                    .parts
                    .iter()
                    .filter_map(|part| {
                        let mut v = part.mesh.vertices.iter();
                        let f = *v.next()?;
                        let first = (along(f), f.z);
                        let ((xl, zl), (xh, zh)) = v.fold((first, first), |(l, h), q| {
                            let x = along(*q);
                            ((l.0.min(x), l.1.min(q.z)), (h.0.max(x), h.1.max(q.z)))
                        });
                        Some((p(xl, floor + zl), p(xh, floor + zh)))
                    })
                    .collect();
                Some((*id, boxes, floor + bhi.z))
            })
            .collect();
        // fixtures that would stand on one another moved apart, away from
        // the stack; their pipe then joins where it really does, shown
        // dotted (George 2026-12-09: "posunie… potrubie bodkované")
        let mut outlines = outlines;
        let mut shifts: Vec<(ElementId, f64)> = vec![];
        let mut placed: Vec<(DVec2, DVec2)> = vec![];
        for (id, boxes, _) in &mut outlines {
            let fx = s
                .fixtures
                .iter()
                .find(|f| f.0 == *id)
                .map_or(0.0, |f| f.1.x);
            let away = if fx < 0.0 { -1.0 } else { 1.0 };
            let gap = 0.05;
            let clash = |boxes: &[(DVec2, DVec2)], dx: f64| {
                boxes.iter().any(|(l, h)| {
                    placed.iter().any(|(pl, ph)| {
                        l.x + dx < ph.x + gap
                            && pl.x < h.x + dx + gap
                            && l.y < ph.y + gap
                            && pl.y < h.y + gap
                    })
                })
            };
            let mut dx = 0.0;
            for _ in 0..60 {
                if !clash(boxes, dx) {
                    break;
                }
                dx += away * 0.1;
            }
            for (l, h) in boxes.iter_mut() {
                l.x += dx;
                h.x += dx;
            }
            placed.extend(boxes.iter().copied());
            shifts.push((*id, dx));
        }
        for (_, boxes, _) in &outlines {
            for (l, h) in boxes {
                xlo = xlo.min(l.x);
                xhi = xhi.max(h.x);
            }
        }
        let width = ((xhi - xlo) * K + LEFT + RIGHT).max(70.0);
        if ox > 0.0 && ox + width > ROW_WIDTH {
            ox = 0.0;
            top -= row_height;
        }
        // paper from the section's metres
        let base = top - (zhi - zlo) * K - 10.0;
        let at = |q: DVec2| p(ox + LEFT + (q.x - xlo) * K, base + (q.y - zlo) * K);
        let (x0, x1) = (ox + 2.0, ox + width - 2.0);
        // the levels across, below ±0 dashed, each with its height
        for z in &levels {
            let y = at(p(xlo, *z)).y;
            let pen = if *z < -1e-6 {
                Pen::Hidden
            } else {
                Pen::Projection
            };
            line(&mut items, p(x0, y), p(x1, y), pen);
            line(
                &mut items,
                p(x0 + 2.0, y),
                p(x0 + 0.9, y + 1.6),
                Pen::Symbol,
            );
            line(
                &mut items,
                p(x0 + 0.9, y + 1.6),
                p(x0 + 3.1, y + 1.6),
                Pen::Symbol,
            );
            line(
                &mut items,
                p(x0 + 3.1, y + 1.6),
                p(x0 + 2.0, y),
                Pen::Symbol,
            );
            text(
                &mut items,
                p(x0 + 4.0, y + 0.6),
                &height(*z),
                TEXT,
                Anchor::Start,
                green,
            );
        }
        // the fixtures in their elevation, their marks over them
        for (id, boxes, top_z) in &outlines {
            for (l, h) in boxes {
                let (l, h) = (at(*l), at(*h));
                items.push(PlanItem::Polygon {
                    id: *id,
                    pen: Pen::Fine,
                    points: vec![l, p(h.x, l.y), h, p(l.x, h.y)],
                });
            }
            let (fx, fz) = s
                .fixtures
                .iter()
                .find(|f| f.0 == *id)
                .map_or((0.0, 0.0), |f| (f.1.x, f.1.y));
            let dx = shifts.iter().find(|x| x.0 == *id).map_or(0.0, |x| x.1);
            if dx.abs() > 1e-6 {
                // dotted from where it is drawn to where it joins
                let (a, b) = (at(p(fx + dx, fz)), at(p(fx, fz)));
                let len = (b - a).length();
                let u = (b - a) / len;
                let mut t = 0.0;
                while t < len {
                    items.push(PlanItem::Curve {
                        id: *id,
                        points: vec![a + u * t, a + u * (t + 0.25).min(len)],
                        rgb: s.pipes.first().map_or([0.0; 3], |q| q.rgb),
                        dashed: false,
                        width: 0.18,
                    });
                    t += 0.9;
                }
            }
            let fx = fx + dx;
            if let Some((_, m)) = marks.iter().find(|m| m.0 == *id) {
                labels.write(
                    &mut items,
                    *id,
                    at(p(fx, *top_z)) + p(0.0, 2.5),
                    m,
                    HEAD,
                    Anchor::Middle,
                    green,
                );
            }
        }
        // its drains' nodes, laid: where, and each arm's way on paper
        let laid: Vec<(&fittings::DrainNode, DVec2, Vec<Option<DVec2>>)> = nodes
            .iter()
            .filter(|n| {
                let has = |a: &fittings::DrainArm| s.pipes.iter().any(|q| q.pipe == a.pipe);
                n.arms.iter().all(|a| has(a) || s.out.contains(&a.pipe))
                    && n.arms.iter().filter(|a| has(a)).count() >= 2
            })
            .filter_map(|n| {
                let here = at(s.lay(n.pos)?);
                let ways = n
                    .arms
                    .iter()
                    .map(|a| {
                        let q = at(s.lay(n.pos + a.dir * a.len.min(0.2))?);
                        let u = q - here;
                        (u.length() > 1e-6).then(|| u.normalize())
                    })
                    .collect();
                Some((n, here, ways))
            })
            .collect();
        // the pipes with their sockets drawn need no arrow of their own
        let socketed: Vec<ElementId> = laid
            .iter()
            .flat_map(|(n, _, _)| n.arms.iter().map(|a| a.pipe))
            .collect();
        // the pipes: the stack solid, those into it dashed, each with its
        // size and the way it drains
        let mut sized: Vec<(ElementId, bool)> = vec![];
        for q in &s.pipes {
            let (a, b) = (at(q.a), at(q.b));
            items.push(PlanItem::Curve {
                id: q.pipe,
                points: vec![a, b],
                rgb: q.rgb,
                dashed: !q.stack,
                width: 0.0,
            });
            if q.a3.distance(q.b3) < SHORT || (a - b).length() < 1.0 {
                continue;
            }
            let mid = (a + b) / 2.0;
            let u = (a - b).normalize();
            if !socketed.contains(&q.pipe) {
                chevron(&mut items, view, mid + u * 0.8, u);
            }
            let vertical = (a.x - b.x).abs() < 1e-6;
            let key = (q.pipe, vertical);
            if sized.contains(&key) {
                continue;
            }
            sized.push(key);
            let size = format!("{:.0}{}", q.outer_mm, if q.insulated { "i" } else { "" });
            if vertical {
                labels.write(
                    &mut items,
                    q.pipe,
                    mid + p(-1.5, 3.0),
                    &size,
                    SMALL,
                    Anchor::End,
                    green,
                );
            } else {
                // not over another pipe's size (two branches laid
                // side by side under the floor)
                let half = size.chars().count() as f64 * SMALL * 0.3;
                let at_ = free_spot(&items, mid + p(-half, 1.2), &size, SMALL);
                labels.write(
                    &mut items,
                    q.pipe,
                    at_ + p(half, 0.0),
                    &size,
                    SMALL,
                    Anchor::Middle,
                    green,
                );
            }
        }
        // the fittings where its pipes meet: a socket at every mouth
        // pointing the way the water runs (two in a reducer's arm), a
        // plug's square on a closed end, and what each piece is
        for (n, here, ways) in &laid {
            let owner = n.arms.first().map_or(view, |a| a.pipe);
            for (i, (a, u)) in n.arms.iter().zip(ways).enumerate() {
                let Some(u) = *u else {
                    continue;
                };
                if n.parts
                    .iter()
                    .any(|x| x.kind == fittings::FittingKind::Plug)
                {
                    // the square closing it, with its diagonal
                    let c = *here - u * 1.0;
                    let (e, f) = (u * 0.9, u.perp() * 0.9);
                    let sq = vec![c + e + f, c + e - f, c - e - f, c - e + f];
                    items.push(PlanItem::Polygon {
                        id: a.pipe,
                        pen: Pen::Projection,
                        points: sq.clone(),
                    });
                    line(&mut items, sq[1], sq[3], Pen::Projection);
                    continue;
                }
                let flow = if a.out { u } else { -u };
                let reds = n
                    .parts
                    .iter()
                    .filter(|x| x.arm == Some(i) && x.kind == fittings::FittingKind::Reducer)
                    .count();
                for k in 0..=reds {
                    let tip = *here + u * (1.3 + 1.3 * k as f64) + flow * 0.7;
                    chevron(&mut items, a.pipe, tip, flow);
                }
            }
            for (arm, t) in node_texts(n) {
                // a piece in an arm written beside it, the branch at the
                // node; not twice at one spot
                let w = arm
                    .and_then(|i| ways.get(i).copied().flatten())
                    .unwrap_or(DVec2::ZERO);
                let spot = *here + w * 4.5 + p(1.2, -2.6);
                let at_ = free_spot(&items, spot, &t, SMALL);
                labels.write(&mut items, owner, at_, &t, SMALL, Anchor::Start, green);
            }
        }
        // its accessories: the vent cap, the cleaning piece
        for e in model.iter() {
            let ElementKind::Valve(v) = &e.kind else {
                continue;
            };
            if !s.pipes.iter().any(|q| q.pipe == v.pipe) {
                continue;
            }
            let Some(ElementKind::Pipe(pp)) = model.get(v.pipe).map(|e| &e.kind) else {
                continue;
            };
            let z = model.level(pp.level).map_or(0.0, |l| l.elevation);
            let w = pp.start.lerp(pp.end, v.t) + DVec3::Z * z;
            let Some(q) = s.lay(w) else {
                continue;
            };
            let c = at(q);
            // as the plans mark it: its maker's product ("HL810-DN100",
            // George's ZTI.005), else its kind's
            let name = creabim_services::drainacc::of_valve(&v.kind, pp, v.product.as_deref())
                .map(|x| x.mark)
                .unwrap_or_else(|| {
                    if e.name.is_empty() {
                        v.kind_def().map_or(v.kind.clone(), |k| k.name.to_string())
                    } else {
                        e.name.clone()
                    }
                });
            // the pipe's way on paper there, upwards (or along it)
            let way = s
                .pipes
                .iter()
                .find(|lp| lp.pipe == v.pipe)
                .map(|lp| at(lp.b) - at(lp.a))
                .filter(|d| d.length() > 1e-6)
                .map_or(p(0.0, 1.0), |d| {
                    let d = d.normalize();
                    if d.y < -1e-6 {
                        -d
                    } else {
                        d
                    }
                });
            let r = 1.2;
            // its right, where George's ZTI.005 puts a cleanout's lid
            let side = -way.perp();
            let diamond =
                |c: DVec2| vec![c + p(0.0, r), c + p(r, 0.0), c + p(0.0, -r), c + p(-r, 0.0)];
            match v.kind.as_str() {
                // the cleaning piece: its lid beside the pipe (ZTI.005)
                "cistiaci" => {
                    let (a, b) = (c + side * 0.4 - way * 1.0, c + side * 0.4 + way * 1.0);
                    line(&mut items, a, b, Pen::Projection);
                    line(&mut items, a, a + side * 0.5, Pen::Projection);
                    line(&mut items, b, b + side * 0.5, Pen::Projection);
                }
                // the condensate's trap or funnel: a cup open upwards
                "kondenzat" => {
                    let pts = [p(-1.2, 1.4), p(-0.45, 0.0), p(0.45, 0.0), p(1.2, 1.4)];
                    for w in pts.windows(2) {
                        line(&mut items, c + w[0], c + w[1], Pen::Projection);
                    }
                }
                // a downpipe's debris trap: the screen's box with its
                // dotted diagonal (tzb-info "Sítový odlučovač")
                "lapac" => {
                    let (a, b) = (p(-1.4, -0.9), p(1.4, 0.9));
                    items.push(PlanItem::Polygon {
                        id: e.id,
                        pen: Pen::Projection,
                        points: vec![c + a, c + p(b.x, a.y), c + b, c + p(a.x, b.y)],
                    });
                    for i in (0..7).step_by(2) {
                        let (s, t) = (i as f64 / 7.0, (i + 1) as f64 / 7.0);
                        line(
                            &mut items,
                            c + a + (b - a) * s,
                            c + a + (b - a) * t,
                            Pen::Projection,
                        );
                    }
                }
                // the vent head: the diamond with its rim across (ZTI.005)
                "hlavica" => {
                    items.push(PlanItem::Polygon {
                        id: e.id,
                        pen: Pen::Projection,
                        points: diamond(c),
                    });
                    line(
                        &mut items,
                        c - side * (r + 0.4),
                        c + side * (r + 0.4),
                        Pen::Projection,
                    );
                }
                _ => items.push(PlanItem::Polygon {
                    id: e.id,
                    pen: Pen::Projection,
                    points: diamond(c),
                }),
            }
            let spot = free_spot(&items, c + p(r + 1.0, -0.8), &name, SMALL);
            labels.write(&mut items, e.id, spot, &name, SMALL, Anchor::Start, green);
        }
        // its mark in a circle under it, with its flows
        let lowest = at(p(0.0, zlo)).y;
        // dragged with its flows
        let owner = s.pipes.iter().find(|q| q.stack).map_or(view, |q| q.pipe);
        let c = p(at(p(0.0, 0.0)).x, lowest - 9.0)
            + if owner == view {
                DVec2::ZERO
            } else {
                labels.next(owner)
            };
        items.push(PlanItem::Arc {
            id: view,
            pen: Pen::Projection,
            center: c,
            radius: 3.5,
            start: 0.0,
            end: std::f64::consts::TAU,
        });
        items.push(PlanItem::Text {
            id: owner,
            at: c + p(0.0, -HEAD * 0.36),
            text: s.mark.clone(),
            size: HEAD,
            align: Anchor::Middle,
            mm: 1.0,
            rgb: Some([0.55, 0.1, 0.1]),
            bold: false,
        });
        // Qww by the formula; where a fixture's DU is more, that is
        // what the stack must take (čl. 6.3.4 b)
        let mut lines = vec![format!("Qww = {} l/s", num(s.qww, 3))];
        if s.max_du > s.qww + 1e-9 {
            lines.push(format!("DUmax = {} l/s", num(s.max_du, 3)));
        }
        lines.push(format!("Qmax = {} l/s (DN {:.0})", num(s.qmax, 1), s.dn));
        for (j, l) in lines.iter().enumerate() {
            text(
                &mut items,
                c + p(5.5, 1.5 - j as f64 * 3.2),
                l,
                SMALL,
                Anchor::Start,
                green,
            );
        }
        ox += width + 6.0;
    }
    PlanView { items }
}

/// The sections as a table, for the export to a spreadsheet: a row for
/// each stack.
pub fn schedule(model: &Model) -> crate::schedule::Schedule {
    use crate::schedule::{Column, Row, Schedule};
    let col = |title: &'static str, width: f64, numeric: bool| Column {
        title,
        field: None,
        width,
        numeric,
        align: None,
    };
    let columns = vec![
        col("Stack", 16.0, false),
        col("DN", 14.0, true),
        col("Qww l/s", 18.0, true),
        col("DUmax l/s", 18.0, true),
        col("Qmax l/s", 18.0, true),
        col("Fixtures", 60.0, false),
    ];
    let marks: Vec<(ElementId, String)> = creabim_services::fixturespec::legend(model, None)
        .into_iter()
        .flat_map(|r| {
            let m = r.spec.mark.clone();
            r.fixtures.into_iter().map(move |f| (f, m.clone()))
        })
        .collect();
    let rows: Vec<Row> = sections(model)
        .into_iter()
        .map(|s| {
            let fx = s
                .fixtures
                .iter()
                .filter_map(|(id, _)| marks.iter().find(|m| m.0 == *id).map(|m| m.1.clone()))
                .collect::<Vec<_>>()
                .join(", ");
            Row {
                id: ElementId::default(),
                cells: vec![
                    s.mark,
                    format!("{:.0}", s.dn),
                    num(s.qww, 3),
                    num(s.max_du, 1),
                    num(s.qmax, 1),
                    fx,
                ],
                group: false,
            }
        })
        .collect();
    let listed = rows.len();
    Schedule {
        category: creabim_core::ScheduleCategory::DrainSections,
        columns,
        rows,
        totals: vec![],
        listed,
        above_totals: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Document, Element, Transaction};
    use glam::DVec2;

    /// A sample house with a WC and a basin draining into a stack that
    /// runs from under the floor up through the roof.
    fn house() -> Document {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut ids = vec![];
        for (key, x) in [("starter/washbasin", 1.0), ("starter/wc", 3.0)] {
            let o = creabim_core::catalogue::starter(key).unwrap();
            let (tx, id) =
                creabim_core::objects::place(doc.model(), &o, level, DVec2::new(x, 3.0), 0.0);
            doc.commit(tx).unwrap();
            ids.push(id);
        }
        let conn = |id| {
            let e = doc.model().get(id).unwrap();
            creabim_core::fixture::connectors(doc.model(), e)
                .into_iter()
                .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
                .unwrap()
                .at
        };
        let (b, w) = (conn(ids[0]), conn(ids[1]));
        let pipe = |a: DVec3, b: DVec3, o: f64, i: f64, n: f64| {
            Element::new(
                "",
                ElementKind::Pipe(Pipe {
                    level,
                    system: "K".into(),
                    start: a,
                    end: b,
                    pipe_type: "PPHT".into(),
                    nominal_mm: n,
                    outer_mm: o,
                    inner_mm: i,
                    height_mm: None,
                    insulation_mm: 0.0,
                    insulation_set: false,
                    mark: None,
                    marks: Vec::new(),
                    turn45: None,
                    fits: vec![],
                }),
            )
        };
        // the stack behind the WC, the basin's pipe along the wall into it
        let s = DVec3::new(w.x, w.y + 0.15, 0.0);
        let at = |z: f64| DVec3::new(s.x, s.y, z);
        let bend = DVec3::new(b.x, s.y, b.z - 0.1);
        let top = pipe(at(0.3), at(8.0), 110.0, 104.6, 100.0);
        let vent = Element::new(
            "",
            ElementKind::Valve(creabim_core::mep::Valve::new(top.id, 1.0, "hlavica")),
        );
        let tx = Transaction::new("drains")
            .insert(pipe(at(-1.0), at(0.02), 110.0, 104.6, 100.0))
            .insert(pipe(at(0.02), at(0.3), 110.0, 104.6, 100.0))
            .insert(top)
            .insert(vent)
            .insert(pipe(w, at(0.02), 110.0, 104.6, 100.0))
            .insert(pipe(b, DVec3::new(b.x, b.y, bend.z), 50.0, 46.4, 50.0))
            .insert(pipe(DVec3::new(b.x, b.y, bend.z), bend, 50.0, 46.4, 50.0))
            .insert(pipe(bend, at(0.3), 50.0, 46.4, 50.0))
            .insert(pipe(
                at(-1.0),
                DVec3::new(s.x, s.y + 4.0, -1.08),
                110.0,
                104.6,
                100.0,
            ));
        doc.commit(tx).unwrap();
        doc
    }

    #[test]
    fn a_stack_gets_its_section_with_its_fixtures_and_its_flow() {
        let doc = house();
        let secs = sections(doc.model());
        assert_eq!(secs.len(), 1, "{secs:#?}");
        let s = &secs[0];
        assert_eq!(s.mark, "K1");
        assert_eq!(s.fixtures.len(), 2);
        assert_eq!(s.dn, 100.0);
        // STN EN 12056-2 čl. 6.3.1: Qww = 0,5·√2,5 = 0,79; the stack
        // must take the WC's DU 2,0 (čl. 6.3.4 b)
        assert!((s.qww - 0.5 * 2.5f64.sqrt()).abs() < 1e-9, "{s:?}");
        assert!((s.max_du - 2.0).abs() < 1e-9, "{s:?}");
        assert_eq!(s.qmax, 4.0);
        // the stack upright on 0, the basin's pipe laid out to its side
        assert!(s
            .pipes
            .iter()
            .filter(|p| p.stack)
            .all(|p| p.a.x == 0.0 && p.b.x == 0.0));
        let far = s.pipes.iter().map(|p| p.b.x.abs()).fold(0.0, f64::max);
        assert!(far > 1.5, "the basin's branch is laid at its length: {far}");
        // drawn with its mark, its flow and the fittings by size
        let d = drawing(ElementId::default(), "Drain sections", doc.model());
        let texts: Vec<&str> = d
            .items
            .iter()
            .filter_map(|it| match it {
                PlanItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"K1"), "{texts:?}");
        assert!(texts.contains(&"Qww = 0,791 l/s"), "{texts:?}");
        assert!(texts.contains(&"DUmax = 2,000 l/s"), "{texts:?}");
        assert!(
            // the maker's branch by its run and branch, as George's
            // sample writes it ("110/50-87°")
            texts.iter().any(|t| t.starts_with("110/50")),
            "{texts:?}"
        );
        assert!(texts.contains(&"±0,000"), "{texts:?}");
        // the vent head as its maker's product, as George's ZTI.005
        assert!(texts.contains(&"HL810-DN100"), "{texts:?}");
        // the stack's tee and the basin's branch with their sockets
        let sockets = d
            .items
            .iter()
            .filter(|it| {
                matches!(
                    it,
                    PlanItem::Line {
                        pen: Pen::Projection,
                        ..
                    }
                )
            })
            .count();
        assert!(sockets >= 8, "{sockets}");
        // no two texts on top of each other
        let boxes: Vec<_> = d
            .items
            .iter()
            .filter(|it| matches!(it, PlanItem::Text { .. }))
            .filter_map(bounds)
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                let clash = a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y;
                assert!(!clash, "{a:?} {b:?} {texts:?}");
            }
        }
    }

    #[test]
    fn a_fixture_joined_below_the_stack_foot_is_in_its_section() {
        // George 2026-12-13 (K4 of RD Baláž): a basin draining into the
        // collector under the floor, a piece downstream of the stack's
        // foot, is part of the stack's branch and is drawn with it
        let mut doc = house();
        let level = doc.model().levels().next().unwrap().0.id;
        let o = creabim_core::catalogue::starter("starter/washbasin").unwrap();
        let (tx, basin) =
            creabim_core::objects::place(doc.model(), &o, level, DVec2::new(1.0, 6.0), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(basin).unwrap();
        let c = creabim_core::fixture::connectors(doc.model(), e)
            .into_iter()
            .find(|c| c.kind == creabim_core::fixture::ConnKind::K)
            .unwrap()
            .at;
        // the collector cut in two where the basin's pipe joins it
        let model = doc.model();
        let (old, start, end) = model
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.end.z < -1.05 => Some((e.clone(), p.start, p.end)),
                _ => None,
            })
            .unwrap();
        let mid = start.lerp(end, 0.5);
        let ElementKind::Pipe(p) = &old.kind else {
            unreachable!()
        };
        let mut first = old.clone();
        if let ElementKind::Pipe(q) = &mut first.kind {
            q.end = mid;
        }
        let mut second = Element::new("", ElementKind::Pipe(p.clone()));
        if let ElementKind::Pipe(q) = &mut second.kind {
            q.start = mid;
        }
        let piece = |a: DVec3, b: DVec3| {
            let mut q = p.clone();
            (q.start, q.end, q.outer_mm, q.inner_mm, q.nominal_mm) = (a, b, 50.0, 46.4, 50.0);
            Element::new("", ElementKind::Pipe(q))
        };
        let low = DVec3::new(c.x, c.y, mid.z + 0.04);
        let tx = Transaction::new("basin below")
            .replace(old.clone(), first)
            .insert(second)
            .insert(piece(c, low))
            .insert(piece(low, mid));
        doc.commit(tx).unwrap();
        let secs = sections(doc.model());
        assert_eq!(secs.len(), 1, "{secs:#?}");
        let s = &secs[0];
        assert_eq!(s.fixtures.len(), 3, "{s:#?}");
        assert!(s.fixtures.iter().any(|f| f.0 == basin));
        // the collector piece out of it is not drawn, its fitting is
        assert_eq!(s.out.len(), 1, "{s:#?}");
        // its pipe is laid at its length to the left of the stack
        let far = s.pipes.iter().map(|q| q.b.x).fold(0.0, f64::min);
        assert!(far < -1.0, "{far}");
    }

    #[test]
    fn a_node_is_written_as_the_sample_writes_it() {
        use fittings::{DrainNode, DrainPart, FittingKind as F};
        let part = |kind, arm, d: &[f64], angle| DrainPart {
            kind,
            arm,
            mark: String::new(),
            label: String::new(),
            code: String::new(),
            d: d.to_vec(),
            angle,
        };
        let n = DrainNode {
            pos: DVec3::ZERO,
            arms: vec![],
            parts: vec![
                part(F::Reducer, Some(2), &[110.0, 75.0], None),
                part(F::Branch, None, &[110.0, 110.0], Some(87.0)),
                part(F::Elbow, Some(2), &[75.0], Some(45.0)),
                part(F::Elbow, Some(2), &[75.0], Some(45.0)),
            ],
            branch: Some(2),
        };
        let t: Vec<String> = node_texts(&n).into_iter().map(|x| x.1).collect();
        assert_eq!(t, ["R 110/75", "110/110/110-87°", "2x75-45°"]);
    }

    #[test]
    fn no_drains_no_sections() {
        let m = creabim_core::sample::sample_house();
        assert!(sections(&m).is_empty());
        let d = drawing(ElementId::default(), "Drain sections", &m);
        assert!(d.items.len() == 2);
    }
}
