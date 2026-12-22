//! A network from the model: the pipes of one system drawn in it, joined
//! where their ends meet (or one ends on another, a tee), and the
//! fixtures whose connectors they reach, as the tree the calculations
//! take. Its root is the free end no fixture stands at: the lowest, where
//! a supply comes up into the building; hot water's is its heater's
//! outlet where one is drawn.

use crate::fixtures::match_fixture;
use crate::network::{AccessoryRole, FittingKind, Network, Node, NodeId, NodeKind, PipeSize};
use crate::pipe_types;
use crate::settings::Settings;
use creabim_core::fixture::{self, ConnKind};
use creabim_core::mep::Pipe;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec3;

/// How near two ends must be to join, m.
const JOIN: f64 = 0.02;
/// How near a pipe's end must be to a fixture's connector, m.
pub(crate) const REACH: f64 = 0.03;

/// A network built from the model, and what of the model each node is.
#[derive(Clone, Debug, Default)]
pub struct ModelNetwork {
    pub net: Network,
    /// The pipe element a pipe node is (part of), by node.
    pub pipes: Vec<Option<ElementId>>,
    /// The fixture a fixture node is, by node.
    pub fixtures: Vec<Option<ElementId>>,
    /// Pipes of the system not reached from the root.
    pub unreached: Vec<ElementId>,
    /// Free ends with no fixture, besides the root.
    pub open_ends: Vec<DVec3>,
    /// Where pipes close a loop: the calculation takes a tree, so one
    /// pipe of each loop is left out.
    pub loops: usize,
    /// Cold water: the water heaters' inlets the pipes reach (equipment
    /// nodes), which take what the hot water draws ([`link_heaters`]).
    pub heater_inlets: Vec<NodeId>,
    /// Drains: the pieces of a stack standing one on the other a little
    /// apart, taken as joined ([`stack_gaps`]).
    pub stack_gaps: Vec<StackGap>,
}

/// How far apart two upright pieces of a drain stack standing one on the
/// other in the same place may be and still be taken as one stack, m:
/// about a fitting's laying length (Wavin AS+ manual 2019 pp. 24–26), so
/// no fitting fits between them; nothing is drawn there, the pieces were
/// only not snapped together (George 2026-12-11: a stack's upper part,
/// its vent out over the roof, 39 mm over the lower part's top, left out
/// of the calculation and of the drawings).
pub const STACK_GAP: f64 = 0.1;

/// Two upright pieces of a drain stack, one over the other in the same
/// place, a little apart ([`STACK_GAP`]): `pipe`'s free end `from`
/// (its start where `start`) belongs at `to`, the end of `onto`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackGap {
    pub pipe: ElementId,
    pub start: bool,
    pub from: DVec3,
    pub to: DVec3,
    pub onto: ElementId,
}

impl StackGap {
    /// How far apart they are, m.
    pub fn len(&self) -> f64 {
        self.from.distance(self.to)
    }
}

/// The gaps between the upright pieces of drain stacks among `ends` (each
/// pipe's id and its ends in the model), closed in `ends`: a free end of
/// an upright piece moved onto the nearest end of another upright piece
/// in the same place that lies on past it, up to [`STACK_GAP`] away.
fn close_stack_gaps(ends: &mut [(ElementId, DVec3, DVec3)]) -> Vec<StackGap> {
    let upright =
        |a: DVec3, b: DVec3| (b - a).truncate().length() < 0.005 && (b.z - a.z).abs() > 0.05;
    let mut out = vec![];
    // first the free ends; then an upper piece's foot that only lying
    // pipes are joined at (George 2026-12-11: his D50 drawn onto the
    // upper piece's foot 53 mm over the lower one's top, both then left
    // out), the lying pipes then joining the stack along it
    for loose in [false, true] {
        for i in 0..ends.len() {
            if !upright(ends[i].1, ends[i].2) {
                continue;
            }
            for start in [true, false] {
                let (e, other) = if start {
                    (ends[i].1, ends[i].2)
                } else {
                    (ends[i].2, ends[i].1)
                };
                let up = e.z > other.z;
                if loose && up {
                    continue;
                }
                // an end something is joined at stays (in the second
                // round: an upright something)
                let joined = ends.iter().enumerate().any(|(j, x)| {
                    j != i
                        && (!loose || upright(x.1, x.2))
                        && (x.1.distance(e) <= JOIN
                            || x.2.distance(e) <= JOIN
                            || inside(x.1, x.2, e).is_some())
                });
                if joined {
                    continue;
                }
                let found = ends
                    .iter()
                    .enumerate()
                    .filter(|&(j, x)| j != i && upright(x.1, x.2))
                    .filter(|(_, x)| x.1.truncate().distance(e.truncate()) < 0.01)
                    // it lies on past the end, the gap between
                    .filter(|(_, x)| {
                        if up {
                            x.1.z.min(x.2.z) > e.z
                        } else {
                            x.1.z.max(x.2.z) < e.z
                        }
                    })
                    .flat_map(|(j, x)| [(j, x.1), (j, x.2)])
                    .filter(|(_, q)| (q.z - e.z).abs() <= STACK_GAP)
                    .min_by(|a, b| (a.1.z - e.z).abs().total_cmp(&(b.1.z - e.z).abs()));
                let Some((j, to)) = found else {
                    continue;
                };
                out.push(StackGap {
                    pipe: ends[i].0,
                    start,
                    from: e,
                    to,
                    onto: ends[j].0,
                });
                if start {
                    ends[i].1 = to;
                } else {
                    ends[i].2 = to;
                }
            }
        }
    }
    out
}

/// The gaps between the upright pieces of the stacks of drain system
/// `code` (see [`STACK_GAP`]), to be closed.
pub fn stack_gaps(model: &Model, code: &str) -> Vec<StackGap> {
    let mut ends: Vec<(ElementId, DVec3, DVec3)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.system == code && p.length() > 1e-6 => {
                let (a, b) = ends(model, p);
                Some((e.id, a, b))
            }
            _ => None,
        })
        .collect();
    close_stack_gaps(&mut ends)
}

struct Seg {
    id: ElementId,
    a: DVec3,
    b: DVec3,
    pipe: Pipe,
    /// Not a pipe: a water meter in its shaft, from the service
    /// connection's end to a site pipe's (its name).
    meter: Option<String>,
    /// The meter is a sewer manhole the drain runs through (its channel
    /// from the pipe in to the pipe out).
    manhole: bool,
}

/// The catalogue key of an object's type.
fn type_key<'a>(model: &'a Model, e: &'a creabim_core::Element) -> Option<&'a str> {
    creabim_core::objects::type_of(model, e)?
        .catalogue
        .as_deref()
}

/// The ends of `p` in the model, m.
fn ends(model: &Model, p: &Pipe) -> (DVec3, DVec3) {
    let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
    (p.start + z, p.end + z)
}

/// Where `p` lies inside `a`–`b` (not at its ends), as the fraction along.
fn inside(a: DVec3, b: DVec3, p: DVec3) -> Option<f64> {
    let d = b - a;
    let l2 = d.length_squared();
    if l2 < 1e-12 {
        return None;
    }
    let t = (p - a).dot(d) / l2;
    let len = l2.sqrt();
    if t * len <= JOIN || (1.0 - t) * len <= JOIN {
        return None;
    }
    ((a + d * t).distance(p) <= JOIN).then_some(t)
}

/// The network of system `code` (SV, TV...) in `model`: none when it has
/// no pipes.
pub fn build(model: &Model, code: &str, s: &Settings) -> Option<ModelNetwork> {
    let pipes: Vec<(ElementId, Pipe)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            // the underfloor heating's own pipes are its design's
            ElementKind::Pipe(p)
                if p.system == code && p.length() > 1e-6 && !creabim_core::mep::is_ufh(e) =>
            {
                Some((e.id, p.clone()))
            }
            _ => None,
        })
        .collect();
    if pipes.is_empty() {
        return None;
    }
    // each pipe's ends; a drain stack's pieces a little apart joined
    let mut at: Vec<(ElementId, DVec3, DVec3)> = pipes
        .iter()
        .map(|(id, p)| {
            let (a, b) = ends(model, p);
            (*id, a, b)
        })
        .collect();
    let drain = creabim_core::mep::systems()
        .iter()
        .find(|x| x.code == code)
        .is_some_and(|x| crate::fittings::is_drain(x.kind));
    let gaps = if drain {
        close_stack_gaps(&mut at)
    } else {
        vec![]
    };
    let ends = |_: &Model, p: &Pipe| -> (DVec3, DVec3) {
        let i = pipes
            .iter()
            .position(|(_, q)| std::ptr::eq(q, p))
            .expect("one of the pipes");
        (at[i].1, at[i].2)
    };
    let ends_all: Vec<DVec3> = at.iter().flat_map(|x| [x.1, x.2]).collect();
    // the valves and accessories on them: where, what and its own ζ
    let valves: Vec<(ElementId, DVec3, AccessoryRole, Option<f64>, &'static str)> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Valve(v) = &e.kind else {
                return None;
            };
            let (_, p) = pipes.iter().find(|(id, _)| *id == v.pipe)?;
            let k = v.kind_def().filter(|k| !k.nocalc && !k.terminal)?;
            let (a, b) = ends(model, p);
            let (role, zeta) = valve_role(k);
            Some((v.pipe, a.lerp(b, v.t), role, zeta, k.name))
        })
        .collect();
    // pipes split where another ends on them, and at their valves
    let mut segs: Vec<Seg> = vec![];
    for (id, p) in &pipes {
        let (a, b) = ends(model, p);
        let mut ts: Vec<f64> = ends_all.iter().filter_map(|&q| inside(a, b, q)).collect();
        ts.extend(
            valves
                .iter()
                .filter(|v| v.0 == *id)
                .filter_map(|v| inside(a, b, v.1)),
        );
        ts.sort_by(f64::total_cmp);
        ts.dedup_by(|x, y| (*x - *y).abs() * a.distance(b) < JOIN);
        let mut at = a;
        for t in ts.into_iter().chain([1.0]) {
            let to = a.lerp(b, t);
            segs.push(Seg {
                id: *id,
                a: at,
                b: to,
                pipe: p.clone(),
                meter: None,
                manhole: false,
            });
            at = to;
        }
    }
    // the points they meet at
    let mut points: Vec<DVec3> = vec![];
    let mut point = |p: DVec3| -> usize {
        if let Some(i) = points.iter().position(|q| q.distance(p) <= JOIN) {
            return i;
        }
        points.push(p);
        points.len() - 1
    };
    let mut edges: Vec<(usize, usize)> = segs.iter().map(|s| (point(s.a), point(s.b))).collect();
    // cold water goes on through the meters in their shafts: the service
    // connection's end to each site pipe's (TP BVS čl. VI.3)
    if code == "SV" {
        let near = |q: DVec3| {
            (0..points.len())
                .filter(|&i| points[i].distance(q) <= REACH)
                .min_by(|&i, &j| points[i].distance(q).total_cmp(&points[j].distance(q)))
        };
        for m in crate::servicepart::meters(model) {
            let Some(i) = near(m.inlet) else { continue };
            for (k, &out) in m.outlets.iter().enumerate() {
                let Some(j) = near(out) else { continue };
                if i == j {
                    continue;
                }
                let pipe = segs
                    .iter()
                    .zip(&edges)
                    .find(|(_, e)| e.0 == i || e.1 == i)
                    .map(|(sg, _)| sg.pipe.clone());
                let Some(pipe) = pipe else { continue };
                segs.push(Seg {
                    id: m.shaft,
                    a: points[i],
                    b: points[j],
                    pipe,
                    meter: Some(if m.outlets.len() > 1 {
                        format!("{} {}", m.name, k + 1)
                    } else {
                        m.name.clone()
                    }),
                    manhole: false,
                });
                edges.push((i, j));
            }
        }
    }
    // a foul drain goes on through a sewer manhole (R.Š., Wavin Tegra):
    // its channel from the pipe at one connection to the pipe at the
    // other (George 2026-12-11: the manhole by the building on the way
    // to the cesspit)
    if code == "K" {
        let holes: Vec<(ElementId, String, Vec<DVec3>)> = model
            .iter()
            .filter(|e| {
                type_key(model, e).and_then(creabim_core::catalogue::site::abbreviation)
                    == Some("R.Š.")
            })
            .map(|e| {
                let floor = match &e.kind {
                    ElementKind::Object(o) => model.level(o.level).map_or(0.0, |l| l.elevation),
                    _ => 0.0,
                };
                let at: Vec<DVec3> = fixture::connectors(model, e)
                    .into_iter()
                    .filter(|c| c.kind == ConnKind::K)
                    .map(|c| c.at + DVec3::Z * floor)
                    .collect();
                (e.id, e.name.clone(), at)
            })
            .collect();
        for (id, name, at) in holes {
            // the pipe end by each connection, in plan (the chamber's
            // depth is the ground's, the pipes' their fall's)
            let ends: Vec<usize> = at
                .iter()
                .filter_map(|c| {
                    (0..points.len())
                        .filter(|&i| points[i].truncate().distance(c.truncate()) <= 0.1)
                        .min_by(|&i, &j| points[i].distance(*c).total_cmp(&points[j].distance(*c)))
                })
                .collect();
            for w in ends.windows(2) {
                let (i, j) = (w[0], w[1]);
                if i == j {
                    continue;
                }
                let pipe = segs
                    .iter()
                    .zip(&edges)
                    .find(|(_, e)| e.0 == i || e.1 == i || e.0 == j || e.1 == j)
                    .map(|(sg, _)| sg.pipe.clone());
                let Some(pipe) = pipe else { continue };
                segs.push(Seg {
                    id,
                    a: points[i],
                    b: points[j],
                    pipe,
                    meter: Some(name.clone()),
                    manhole: true,
                });
                edges.push((i, j));
            }
        }
    }
    let mut adj: Vec<Vec<usize>> = vec![vec![]; points.len()];
    for (k, &(i, j)) in edges.iter().enumerate() {
        adj[i].push(k);
        adj[j].push(k);
    }
    // fixtures at their connectors of this system
    let mut at_point: Vec<Option<(ElementId, &'static str, String, f64)>> =
        vec![None; points.len()];
    for e in model.iter() {
        let Some(family) = fixture::family_of(model, e) else {
            continue;
        };
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
        for c in fixture::connectors(model, e) {
            if c.kind.code() != code || !matches!(c.kind, ConnKind::SV | ConnKind::TV | ConnKind::K)
            {
                continue;
            }
            let at = c.at + DVec3::Z * floor;
            if let Some(i) = (0..points.len())
                .filter(|&i| adj[i].len() == 1 && points[i].distance(at) <= REACH)
                .min_by(|&i, &j| points[i].distance(at).total_cmp(&points[j].distance(at)))
            {
                at_point[i] = Some((e.id, family, e.name.clone(), c.dn));
            }
        }
    }
    // a dishwasher by a sink drains by its hose into the sink's trap
    // (fixturespec::sink_of): it hangs on where the sink does
    let mut by_sink: Vec<Vec<(ElementId, &'static str, String, f64)>> = vec![vec![]; points.len()];
    if code == "K" {
        for e in model.iter() {
            let Some(sink) = crate::fixturespec::sink_of(model, e) else {
                continue;
            };
            if at_point.iter().flatten().any(|x| x.0 == e.id) {
                continue;
            }
            let Some(i) = at_point
                .iter()
                .position(|x| x.as_ref().is_some_and(|x| x.0 == sink))
            else {
                continue;
            };
            let Some(family) = fixture::family_of(model, e) else {
                continue;
            };
            let dn = fixture::connectors(model, e)
                .iter()
                .find(|c| c.kind == ConnKind::K)
                .map_or(40.0, |c| c.dn);
            by_sink[i].push((e.id, family, e.name.clone(), dn));
        }
    }
    // where plant stands (a water heater's cold inlet, its hot outlet)
    let conn = if code == "TV" {
        ConnKind::TV
    } else {
        ConnKind::SV
    };
    let plant: Vec<usize> = if matches!(code, "SV" | "TV") {
        creabim_core::autovalves::plant_connectors(model, conn)
            .into_iter()
            .filter_map(|at| {
                (0..points.len())
                    .filter(|&i| adj[i].len() == 1 && points[i].distance(at) <= REACH)
                    .min_by(|&i, &j| points[i].distance(at).total_cmp(&points[j].distance(at)))
            })
            .collect()
    } else {
        vec![]
    };
    // a water heater: plant with both a cold inlet and a hot outlet
    let heaters: Vec<DVec3> = if code == "SV" {
        heater_inlets(model)
    } else {
        vec![]
    };
    // the root: hot water sets out of its heater; else the lowest free
    // end with no fixture and no plant, else the lowest end
    let free: Vec<usize> = (0..points.len())
        .filter(|&i| adj[i].len() == 1 && at_point[i].is_none() && !plant.contains(&i))
        .collect();
    let lowest = |v: &[usize]| {
        v.iter()
            .copied()
            .min_by(|&i, &j| points[i].z.total_cmp(&points[j].z))
    };
    let all: Vec<usize> = (0..points.len()).filter(|&i| adj[i].len() == 1).collect();
    let heater = if code == "TV" {
        plant.first().copied()
    } else {
        None
    };
    // behind a meter shaft the public main's end of the service
    // connection
    let main: Vec<usize> = if segs.iter().any(|sg| sg.meter.is_some() && !sg.manhole) {
        let parts = crate::servicepart::parts(model);
        free.iter()
            .copied()
            .filter(|&i| {
                adj[i].iter().any(|&k| {
                    parts.get(&segs[k].id) == Some(&crate::servicepart::ServicePart::Connection)
                })
            })
            .collect()
    } else {
        vec![]
    };
    let root = heater
        .or_else(|| lowest(&main))
        .or_else(|| lowest(&free))
        .or_else(|| lowest(&all))
        .unwrap_or(0);

    let mut out = ModelNetwork {
        stack_gaps: gaps,
        ..ModelNetwork::default()
    };
    let mut used = vec![false; segs.len()];
    let mut seen = vec![false; points.len()];
    seen[root] = true;
    let mut valve_done = vec![false; valves.len()];
    // depth first: (point reached, the segment it came by, the node to hang on)
    let &first = adj[root].first()?;
    let mut stack: Vec<(usize, usize, Option<NodeId>, bool)> = vec![(root, first, None, false)];
    while let Some((from, k, parent, branch)) = stack.pop() {
        if used[k] {
            continue;
        }
        used[k] = true;
        let (i, j) = edges[k];
        let to = if i == from { j } else { i };
        let sg = &segs[k];
        let (a, b) = if i == from {
            (sg.a, sg.b)
        } else {
            (sg.b, sg.a)
        };
        if seen[to] {
            out.loops += 1;
            continue;
        }
        seen[to] = true;
        let mut here = if let Some(name) = &sg.meter {
            let mut n = point_node(NodeKind::Accessory, [b.x, b.y, b.z], out.net.nodes.len());
            n.role = if sg.manhole {
                AccessoryRole::Other
            } else {
                AccessoryRole::WaterMeter
            };
            n.name = name.clone();
            n.is_branch = branch;
            add(&mut out, parent, n, None, None)
        } else {
            let mut node = pipe_node(&sg.pipe, a, b, out.net.nodes.len());
            node.is_branch = branch;
            add(&mut out, parent, node, Some(sg.id), None)
        };
        let dir = (b - a).normalize_or_zero();
        let next: Vec<usize> = adj[to].iter().copied().filter(|&n| !used[n]).collect();
        let fx = at_point[to].clone();
        let outs = next.len() + usize::from(fx.is_some());
        let p = [b.x, b.y, b.z];
        // the valves standing here, one after another
        for (k, v) in valves.iter().enumerate() {
            if valve_done[k] || v.1.distance(b) > JOIN {
                continue;
            }
            valve_done[k] = true;
            let mut n = point_node(NodeKind::Accessory, p, out.net.nodes.len());
            n.role = v.2;
            n.zeta_override = v.3;
            n.name = v.4.to_string();
            here = add(&mut out, Some(here), n, None, None);
        }
        if outs == 0 {
            // a water heater's inlet is no end left open: it takes the
            // hot water's flow
            if to != root && code == "SV" && heaters.iter().any(|h| h.distance(b) <= REACH) {
                let mut n = point_node(NodeKind::Equipment, p, out.net.nodes.len());
                n.is_linked_equipment = true;
                n.name = "TV".into();
                let i = add(&mut out, Some(here), n, None, None);
                out.heater_inlets.push(i);
            } else if to != root && !plant.contains(&to) {
                out.open_ends.push(b);
                let n = point_node(NodeKind::OpenEnd, p, out.net.nodes.len());
                add(&mut out, Some(here), n, None, None);
            }
            continue;
        }
        // the run goes on along the straightest way; the others branch
        let along = |n: usize| {
            let (x, y) = edges[n];
            let o = if x == to { y } else { x };
            (points[o] - points[to]).normalize_or_zero().dot(dir)
        };
        let mut next = next;
        next.sort_by(|&x, &y| along(y).total_cmp(&along(x)));
        if outs >= 2 {
            let mut t = point_node(NodeKind::Fitting, p, out.net.nodes.len());
            t.fitting = if outs == 2 {
                FittingKind::Tee
            } else {
                FittingKind::Cross
            };
            here = add(&mut out, Some(here), t, None, None);
        } else if let Some(&n) = next.first() {
            let turn = along(n).clamp(-1.0, 1.0).acos().to_degrees();
            if turn > 1.0 {
                let mut el = point_node(NodeKind::Fitting, p, out.net.nodes.len());
                el.fitting = FittingKind::Elbow;
                el.elbow_angle_deg = turn.min(180.0);
                here = add(&mut out, Some(here), el, None, None);
            }
        }
        if let Some((id, family, name, dn)) = fx {
            let mut n = point_node(NodeKind::Fixture, p, out.net.nodes.len());
            n.name = if name.is_empty() {
                family.to_string()
            } else {
                name.clone()
            };
            let mut data = match_fixture(&s.fixtures, &s.unknown_fixture, family, &name);
            data.connector_nominal_mm = dn;
            n.fixture = Some(data);
            add(&mut out, Some(here), n, None, Some(id));
            // and a dishwasher draining into its trap
            for (id, family, name, dn) in &by_sink[to] {
                let mut n = point_node(NodeKind::Fixture, p, out.net.nodes.len());
                n.name = if name.is_empty() {
                    family.to_string()
                } else {
                    name.clone()
                };
                let mut data = match_fixture(&s.fixtures, &s.unknown_fixture, family, name);
                data.connector_nominal_mm = *dn;
                n.fixture = Some(data);
                add(&mut out, Some(here), n, None, Some(*id));
            }
        }
        // pushed in reverse, so the run is taken first
        for (m, &n) in next.iter().enumerate().rev() {
            stack.push((to, n, Some(here), m > 0));
        }
    }
    let mut reached: Vec<ElementId> = out.pipes.iter().flatten().copied().collect();
    reached.sort();
    reached.dedup();
    out.unreached = pipes
        .iter()
        .map(|(id, _)| *id)
        .filter(|id| reached.binary_search(id).is_err())
        .collect();
    Some(out)
}

/// The cold inlets of the water heaters in the model (objects that are
/// no fixture with a cold and a hot water connector), m.
fn heater_inlets(model: &Model) -> Vec<DVec3> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        if fixture::family_of(model, e).is_some() {
            continue;
        }
        let c = fixture::connectors(model, e);
        if !c.iter().any(|c| c.kind == ConnKind::TV) {
            continue;
        }
        let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
        out.extend(
            c.iter()
                .filter(|c| c.kind == ConnKind::SV)
                .map(|c| c.at + DVec3::Z * floor),
        );
    }
    out
}

/// Hands each water heater's inlet in cold water network `cold` the
/// hot water's design flow `hot_flow_ls` and `hot_required_pa`, the
/// pressure the hot water needs at the heater's outlet. STN 73 6655,
/// 5.1.3: the design flow is found for cold and hot water apart; before
/// the cold water's branch to the heater they are not added, the pipe
/// takes the larger of the two.
pub fn link_heaters(cold: &mut ModelNetwork, hot_flow_ls: f64, hot_required_pa: f64) {
    for &i in &cold.heater_inlets {
        let n = &mut cold.net.nodes[i];
        n.linked_flow_ls = hot_flow_ls;
        n.leaf_required_pa = hot_required_pa;
    }
}

/// What a valve is to the calculation: the role whose ζ the settings
/// give, or for the kinds they don't know its own ζ.
fn valve_role(k: &creabim_core::mep::ValveKind) -> (AccessoryRole, Option<f64>) {
    type R = AccessoryRole;
    match k.code {
        "uzaver" => (R::ShutOff, None),
        "spatna" => (R::CheckValve, None),
        "filter" => (R::Strainer, None),
        "redukcny" => (R::PressureReducer, None),
        "vyvazovaci" => (R::Balancing, None),
        "vodomer" => (R::WaterMeter, None),
        "krabica" => (R::ValveBox, None),
        "odvzdusnenie" | "vypustenie" => (R::TeeTap, None),
        _ => (R::Other, k.zeta),
    }
}

fn add(
    out: &mut ModelNetwork,
    parent: Option<NodeId>,
    node: Node,
    pipe: Option<ElementId>,
    fixture: Option<ElementId>,
) -> NodeId {
    let i = out.net.add(parent, node);
    out.pipes.push(pipe);
    out.fixtures.push(fixture);
    i
}

fn point_node(kind: NodeKind, p: [f64; 3], n: usize) -> Node {
    Node {
        id: (n + 1).to_string(),
        kind,
        p1: p,
        p2: p,
        elbow_angle_deg: 90.0,
        ..Default::default()
    }
}

fn pipe_node(p: &Pipe, a: DVec3, b: DVec3, n: usize) -> Node {
    let t = pipe_types::by_id(&p.pipe_type);
    let size = PipeSize {
        nominal_mm: p.nominal_mm,
        inner_mm: p.inner_mm,
    };
    let sizes = t.map(|t| t.calc_sizes()).unwrap_or_default();
    let mut node = Node::pipe(
        &(n + 1).to_string(),
        [a.x, a.y, a.z],
        [b.x, b.y, b.z],
        size,
        sizes,
    );
    if let Some(t) = t {
        node.roughness_m = t.roughness_m();
        node.material = t.id.clone();
    }
    node
}

/// What the calculation found for one pipe of the model: the largest flow
/// along it, and the size proposed there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeResult {
    pub flow_ls: f64,
    pub velocity_ms: f64,
    pub r_pa_per_m: f64,
    pub proposed: Option<PipeSize>,
    pub on_critical_path: bool,
}

/// The calculation's findings, by pipe element.
pub fn pipe_results(m: &ModelNetwork) -> Vec<(ElementId, PipeResult)> {
    let mut out: Vec<(ElementId, PipeResult)> = vec![];
    for (i, n) in m.net.nodes.iter().enumerate() {
        let Some(id) = m.pipes[i] else { continue };
        let r = PipeResult {
            flow_ls: n.flow_ls,
            velocity_ms: n.velocity_ms,
            r_pa_per_m: n.r_pa_per_m,
            proposed: n.proposed,
            on_critical_path: n.on_critical_path,
        };
        match out.iter_mut().find(|(x, _)| *x == id) {
            Some((_, old)) => {
                if r.flow_ls > old.flow_ls {
                    *old = PipeResult {
                        on_critical_path: old.on_critical_path || r.on_critical_path,
                        ..r
                    };
                } else {
                    old.on_critical_path |= r.on_critical_path;
                }
            }
            None => out.push((id, r)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Document, Element, Transaction};
    use glam::DVec2;

    fn pipe(level: ElementId, code: &str, a: [f64; 3], b: [f64; 3]) -> Element {
        let t = pipe_types::by_id("HERZ").unwrap();
        let s = t.size(16.0).unwrap();
        Element::new(
            "pipe",
            ElementKind::Pipe(Pipe {
                level,
                system: code.into(),
                start: DVec3::from(a),
                end: DVec3::from(b),
                pipe_type: t.id.clone(),
                nominal_mm: s.nominal_mm,
                outer_mm: s.outer_mm,
                inner_mm: s.inner_mm,
                height_mm: None,
                insulation_mm: 0.0,
                insulation_set: false,
                mark: None,
                marks: Vec::new(),
                turn45: None,
                fits: vec![],
            }),
        )
    }

    /// Two basins on a cold water main coming up through the floor, the
    /// first on a tee part way along it.
    fn two_basins() -> (Document, ElementId) {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let basin = creabim_core::catalogue::starter("starter/washbasin").unwrap();
        for x in [1.0, 4.0] {
            let (tx, _) =
                creabim_core::objects::place(doc.model(), &basin, level, DVec2::new(x, 3.0), 0.0);
            doc.commit(tx).unwrap();
        }
        let mut tx = Transaction::new("pipes");
        for (a, b) in [
            ([0.0, 2.5, -0.5], [0.0, 2.5, 0.3]),
            ([0.0, 2.5, 0.3], [4.08, 2.5, 0.3]),
            ([1.08, 2.5, 0.3], [1.08, 2.98, 0.3]),
            ([1.08, 2.98, 0.3], [1.08, 2.98, 0.55]),
            ([4.08, 2.5, 0.3], [4.08, 2.98, 0.3]),
            ([4.08, 2.98, 0.3], [4.08, 2.98, 0.55]),
        ] {
            tx = tx.insert(pipe(level, "SV", a, b));
        }
        // hot water elsewhere is another network
        tx = tx.insert(pipe(level, "TV", [9.0, 9.0, 0.3], [9.0, 8.0, 0.3]));
        doc.commit(tx).unwrap();
        (doc, level)
    }

    #[test]
    fn pipes_and_basins_make_a_tree_from_where_the_main_comes_in() {
        let (doc, _) = two_basins();
        let s = Settings::default();
        let mut m = build(doc.model(), "SV", &s).unwrap();
        let net = &m.net;
        assert_eq!(net.root().p1, [0.0, 2.5, -0.5], "the lowest free end");
        let kinds = |k: NodeKind| net.nodes.iter().filter(|n| n.kind == k).count();
        // the main is split at the tee: 7 pipes from 6
        assert_eq!(kinds(NodeKind::Pipe), 7);
        assert_eq!(kinds(NodeKind::Fixture), 2);
        assert_eq!(kinds(NodeKind::OpenEnd), 0);
        let tees = net
            .nodes
            .iter()
            .filter(|n| n.fitting == FittingKind::Tee)
            .count();
        assert_eq!(tees, 1);
        assert!(net.nodes.iter().any(|n| n.fitting == FittingKind::Elbow));
        let fx = net.nodes.iter().find_map(|n| n.fixture.as_ref()).unwrap();
        assert!(fx.matched, "{}", fx.rule);
        assert_eq!(fx.connector_nominal_mm, 15.0);
        assert!(m.unreached.is_empty() && m.open_ends.is_empty() && m.loops == 0);

        let r = crate::water(&s, &mut m.net, crate::SystemKind::ColdWater, true, None);
        assert!(r.root_flow_ls > 0.0 && r.required_pa > 0.0, "{r:?}");
        let res = pipe_results(&m);
        assert_eq!(res.len(), 6, "a result for every pipe drawn");
        assert!(res
            .iter()
            .all(|(_, p)| p.flow_ls > 0.0 && p.proposed.is_some()));
    }

    #[test]
    fn valves_on_the_pipes_add_their_losses() {
        let (mut doc, _) = two_basins();
        let s = Settings::default();
        let mut plain = build(doc.model(), "SV", &s).unwrap();
        let before = crate::water(&s, &mut plain.net, crate::SystemKind::ColdWater, true, None);
        // a shut-off and a water meter on the riser, a vent head that
        // takes no part in the calculation
        let riser = doc
            .model()
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Pipe(p) if p.system == "SV" && p.start.z < 0.0 => Some(e.id),
                _ => None,
            })
            .unwrap();
        let mut tx = Transaction::new("valves");
        for (t, kind) in [(0.3, "uzaver"), (0.6, "vodomer"), (0.8, "hlavica")] {
            tx = tx.insert(Element::new(
                kind,
                ElementKind::Valve(creabim_core::mep::Valve::new(riser, t, kind)),
            ));
        }
        doc.commit(tx).unwrap();
        let mut m = build(doc.model(), "SV", &s).unwrap();
        let acc: Vec<_> = m
            .net
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Accessory)
            .map(|n| n.role)
            .collect();
        assert_eq!(acc, vec![AccessoryRole::ShutOff, AccessoryRole::WaterMeter]);
        // the riser is three pipes now, still one in the model
        let kinds = |k: NodeKind| m.net.nodes.iter().filter(|n| n.kind == k).count();
        assert_eq!(kinds(NodeKind::Pipe), 9);
        let after = crate::water(&s, &mut m.net, crate::SystemKind::ColdWater, true, None);
        assert!((after.root_flow_ls - before.root_flow_ls).abs() < 1e-12);
        assert!(
            after.required_pa > before.required_pa,
            "{after:?} {before:?}"
        );
        assert_eq!(pipe_results(&m).len(), 6);
        assert!(m.unreached.is_empty() && m.loops == 0);
    }

    #[test]
    fn a_water_heater_takes_cold_water_and_hot_water_sets_out_of_it() {
        use creabim_core::catalogue::heat::{unit, HeatKind};
        let (mut doc, level) = two_basins();
        let tank = unit(HeatKind::Cylinder, 200);
        let (tx, id) =
            creabim_core::objects::place(doc.model(), &tank, level, DVec2::new(8.0, 2.0), 0.0);
        doc.commit(tx).unwrap();
        let e = doc.model().get(id).unwrap();
        let c = fixture::connectors(doc.model(), e);
        let at = |k: ConnKind| c.iter().find(|c| c.kind == k).unwrap().at;
        let (sv, tv) = (at(ConnKind::SV), at(ConnKind::TV));
        // cold water on to the cylinder's inlet, lower than where the
        // main comes in from the side; hot water from its outlet
        let mut tx = Transaction::new("pipes");
        for (code, a, b) in [
            ("SV", [4.08, 2.5, 0.3], [sv.x, 2.5, 0.3]),
            ("SV", [sv.x, 2.5, 0.3], [sv.x, sv.y, 0.3]),
            ("SV", [sv.x, sv.y, 0.3], [sv.x, sv.y, sv.z]),
            ("TV", [tv.x, tv.y, tv.z], [tv.x, tv.y, 2.4]),
            ("TV", [tv.x, tv.y, 2.4], [9.0, 9.0, 2.4]),
            ("TV", [9.0, 9.0, 2.4], [9.0, 9.0, 0.3]),
        ] {
            tx = tx.insert(pipe(level, code, a, b));
        }
        // and on to the first basin's hot connector
        let hot = doc
            .model()
            .iter()
            .flat_map(|e| fixture::connectors(doc.model(), e))
            .filter(|c| c.kind == ConnKind::TV && (c.at - sv).length() > 1.0)
            .min_by(|a, b| a.at.x.total_cmp(&b.at.x))
            .unwrap()
            .at;
        for (a, b) in [
            ([9.0, 8.0, 0.3], [hot.x, 8.0, 0.3]),
            ([hot.x, 8.0, 0.3], [hot.x, hot.y, 0.3]),
            ([hot.x, hot.y, 0.3], [hot.x, hot.y, hot.z]),
        ] {
            tx = tx.insert(pipe(level, "TV", a, b));
        }
        doc.commit(tx).unwrap();
        let s = Settings::default();
        // lift the connection over the inlet: the root stays the connection
        let mut doc2 = doc;
        let riser = doc2
            .model()
            .iter()
            .find(
                |e| matches!(&e.kind, ElementKind::Pipe(p) if p.system == "SV" && p.start.z < 0.0),
            )
            .unwrap()
            .clone();
        let mut lifted = riser.clone();
        if let ElementKind::Pipe(p) = &mut lifted.kind {
            p.start.z = 0.25;
        }
        doc2.commit(Transaction::new("lift").replace(riser, lifted))
            .unwrap();
        assert!(sv.z < 0.25);
        let m = build(doc2.model(), "SV", &s).unwrap();
        assert_eq!(m.net.root().p1, [0.0, 2.5, 0.25]);
        assert!(m.open_ends.is_empty() && m.unreached.is_empty());
        let mut h = build(doc2.model(), "TV", &s).unwrap();
        let r = h.net.root().p1;
        assert!((DVec3::from(r) - tv).length() < 1e-9, "{r:?} {tv}");
        // the cold water into the heater carries what the hot draws
        assert_eq!(m.heater_inlets.len(), 1);
        let hr = crate::water(&s, &mut h.net, crate::SystemKind::HotWater, true, None);
        assert!(hr.root_flow_ls > 0.0);
        let mut m = m;
        let alone = {
            let mut c = m.clone();
            crate::water(&s, &mut c.net, crate::SystemKind::ColdWater, true, None).root_flow_ls
        };
        link_heaters(&mut m, hr.root_flow_ls, hr.required_pa);
        let cr = crate::water(&s, &mut m.net, crate::SystemKind::ColdWater, true, None);
        let inlet = m.net.nodes[m.heater_inlets[0]].parent.unwrap();
        let q = m.net.nodes[inlet].flow_ls;
        assert!(
            (q - hr.root_flow_ls).abs() < 1e-9,
            "{q} {}",
            hr.root_flow_ls
        );
        // before the branch to the heater the larger, not the sum
        assert!(
            (cr.root_flow_ls - alone.max(q)).abs() < 1e-9,
            "{} {alone} {q}",
            cr.root_flow_ls
        );
        assert!(cr.required_pa > hr.required_pa);
    }

    #[test]
    fn a_system_with_no_pipes_has_no_network() {
        let (doc, _) = two_basins();
        assert!(build(doc.model(), "K", &Settings::default()).is_none());
        let tv = build(doc.model(), "TV", &Settings::default()).unwrap();
        // a lone pipe: one end is its root, the other open
        assert_eq!(tv.open_ends.len(), 1);
    }
}
