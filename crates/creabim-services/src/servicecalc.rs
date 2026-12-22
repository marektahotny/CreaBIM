//! The water service connection calculated with what is behind its
//! meters (TP BVS, a.s., 07/2025, čl. VI.3–VI.4): the connection carries
//! the fixtures of every site pipe behind it, their design flow found
//! for all of them together by the method the settings give (STN 73 6655
//! from qA and φ, or the loading units), so a shaft with two meters
//! sizes it for both buildings. A site pipe to a building not drawn takes that building's
//! fixtures from a table of how many of each there are.

use crate::fixtures::FixtureData;
use crate::model::ModelNetwork;
use crate::network::{AccessoryRole, FittingKind, NodeId, NodeKind, PipeSize};
use crate::servicepart::{self, ServicePart};
use crate::settings::Settings;
use creabim_core::{ElementId, Model};
use serde::{Deserialize, Serialize};

/// What the water calculation's window takes besides the model: the
/// buildings not drawn, and the people behind each meter for its demand
/// Qh (vyhl. 684/2006).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceInputs {
    pub outside: Vec<OutsideBuilding>,
    pub commune: crate::waterdemand::Commune,
    pub housing_estate: bool,
    /// By meter, in the order of [`ServiceSummary::meters`].
    pub dwellings: Vec<crate::waterdemand::Dwelling>,
    /// By meter as `dwellings`: the amenities, employees and animals
    /// (vyhl. 684/2006, Príloha č. 1 B, C, D).
    pub consumers: Vec<crate::waterdemand::Consumers>,
}

/// A building the model doesn't draw, at the open end of a site pipe.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutsideBuilding {
    /// The site pipe that ends open where the building would be.
    pub pipe: Option<ElementId>,
    pub name: String,
    pub fixtures: Vec<OutsideFixture>,
}

/// So many fixtures of one kind (a rule of the settings, by its name).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OutsideFixture {
    pub rule: String,
    pub count: u32,
}

impl OutsideBuilding {
    /// Σ LU of its fixtures.
    pub fn sum_lu(&self, s: &Settings) -> f64 {
        self.sum(s, |r| r.lu)
    }

    /// Σ qA of its fixtures by STN 73 6655, l/s.
    pub fn sum_qa_stn(&self, s: &Settings) -> f64 {
        self.sum(s, |r| r.qa_stn)
    }

    fn sum(&self, s: &Settings, v: impl Fn(&crate::fixtures::FixtureRule) -> f64) -> f64 {
        self.fixtures
            .iter()
            .filter_map(|f| {
                s.fixtures
                    .iter()
                    .find(|r| r.name == f.rule)
                    .map(|r| v(r) * f.count as f64)
            })
            .sum()
    }
}

/// The pipe node `n` lies on, or the nearest one upstream.
fn pipe_of(m: &ModelNetwork, n: NodeId) -> Option<ElementId> {
    let mut x = Some(n);
    while let Some(i) = x {
        if let Some(id) = m.pipes[i] {
            return Some(id);
        }
        x = m.net.nodes[i].parent;
    }
    None
}

/// The site pipes behind a meter that end open: where a building not
/// drawn would be fed.
pub fn open_site_pipes(model: &Model, m: &ModelNetwork) -> Vec<ElementId> {
    let parts = servicepart::parts(model);
    let mut out: Vec<ElementId> = m
        .net
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.kind == NodeKind::OpenEnd)
        .filter_map(|(i, _)| pipe_of(m, i))
        .filter(|id| parts.get(id) == Some(&ServicePart::Site))
        .collect();
    out.dedup();
    out
}

/// The buildings not drawn hung on their site pipes' open ends, each
/// fixture of the table as a fixture there.
pub fn attach(m: &mut ModelNetwork, s: &Settings, outside: &[OutsideBuilding]) {
    let ends: Vec<NodeId> = (0..m.net.nodes.len())
        .filter(|&i| m.net.nodes[i].kind == NodeKind::OpenEnd)
        .collect();
    for i in ends {
        let Some(pipe) = pipe_of(m, i) else { continue };
        let Some(b) = outside.iter().find(|b| b.pipe == Some(pipe)) else {
            continue;
        };
        let p = m.net.nodes[i].p1;
        let mut added = false;
        for f in &b.fixtures {
            let Some(rule) = s.fixtures.iter().find(|r| r.name == f.rule) else {
                continue;
            };
            for _ in 0..f.count {
                let mut n = crate::network::Node {
                    id: m.net.nodes.len().to_string(),
                    name: format!("{} – {}", b.name, rule.name),
                    kind: NodeKind::Fixture,
                    p1: p,
                    p2: p,
                    ..Default::default()
                };
                n.fixture = Some(FixtureData::from_rule(rule, true));
                m.net.add(Some(i), n);
                m.pipes.push(None);
                m.fixtures.push(None);
                added = true;
            }
        }
        if added {
            // no longer an end left open: the building's way in
            let n = &mut m.net.nodes[i];
            n.kind = NodeKind::Fitting;
            n.fitting = FittingKind::Other;
            n.zeta_override = Some(0.0);
            n.name = b.name.clone();
            let at = glam::DVec3::from(p);
            m.open_ends.retain(|q| q.distance(at) > 1e-6);
        }
    }
}

/// One meter and what goes through it.
#[derive(Clone, Debug, PartialEq)]
pub struct MeterFlow {
    pub name: String,
    pub flow_ls: f64,
    pub sum_lu: f64,
    pub fixtures: usize,
}

/// The water service connection as calculated.
#[derive(Clone, Debug, PartialEq)]
pub struct ServiceSummary {
    pub pipes: Vec<ElementId>,
    /// Its design flow, l/s, and what it is from.
    pub flow_ls: f64,
    pub sum_lu: f64,
    pub fixtures: usize,
    /// The one size it is laid in (TP BVS čl. VI.2c): the largest
    /// proposed along it.
    pub proposed: Option<PipeSize>,
    pub velocity_ms: f64,
    pub meters: Vec<MeterFlow>,
}

/// The meter sizes TP BVS (07/2025, čl. VI.3v and VI.3w) gives for a
/// service connection of PE outside diameter `d_mm` (Qn(Q3) ≤ 10 m³/h);
/// none past D 63.
pub fn meter_dn(d_mm: f64) -> &'static [u32] {
    match d_mm.round() as i64 {
        25 => &[15],
        32 => &[20],
        40 | 50 => &[25, 20],
        63 => &[40, 25, 20],
        _ => &[],
    }
}

/// The connection's figures, and its pipes all given its largest
/// proposed size (one size along it, TP BVS čl. VI.2c). None without a
/// meter shaft drawn on the network.
pub fn summary(model: &Model, m: &mut ModelNetwork) -> Option<ServiceSummary> {
    let meters: Vec<NodeId> = (0..m.net.nodes.len())
        .filter(|&i| {
            let n = &m.net.nodes[i];
            n.kind == NodeKind::Accessory
                && n.role == AccessoryRole::WaterMeter
                && m.pipes[i].is_none()
        })
        .collect();
    if meters.is_empty() {
        return None;
    }
    let parts = servicepart::parts(model);
    let nodes: Vec<NodeId> = (0..m.net.nodes.len())
        .filter(|&i| m.pipes[i].is_some_and(|id| parts.get(&id) == Some(&ServicePart::Connection)))
        .collect();
    let mut pipes: Vec<ElementId> = nodes.iter().filter_map(|&i| m.pipes[i]).collect();
    pipes.sort();
    pipes.dedup();
    let top = nodes
        .iter()
        .copied()
        .max_by(|&a, &b| m.net.nodes[a].flow_ls.total_cmp(&m.net.nodes[b].flow_ls));
    let proposed = nodes
        .iter()
        .filter_map(|&i| m.net.nodes[i].proposed)
        .max_by(|a, b| a.nominal_mm.total_cmp(&b.nominal_mm));
    if let Some(size) = proposed {
        for &i in &nodes {
            m.net.nodes[i].proposed = Some(size);
        }
    }
    let (flow_ls, sum_lu, fixtures) = top.map_or((0.0, 0.0, 0), |i| {
        let n = &m.net.nodes[i];
        (n.flow_ls, n.sum_lu, n.fixture_count)
    });
    let velocity_ms = proposed.map_or(0.0, |p| {
        crate::hydraulics::velocity(flow_ls, p.inner_mm / 1000.0)
    });
    Some(ServiceSummary {
        pipes,
        flow_ls,
        sum_lu,
        fixtures,
        proposed,
        velocity_ms,
        meters: meters
            .iter()
            .map(|&i| {
                let n = &m.net.nodes[i];
                MeterFlow {
                    name: n.name.clone(),
                    flow_ls: n.flow_ls,
                    sum_lu: n.sum_lu,
                    fixtures: n.fixture_count,
                }
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model as net, SystemKind};
    use creabim_core::mep::Pipe;
    use creabim_core::{Element, ElementKind, Level, Transaction};
    use glam::{DVec2, DVec3};

    fn pipe(level: ElementId, a: DVec3, b: DVec3) -> Element {
        Element::new(
            "pipe",
            ElementKind::Pipe(Pipe {
                level,
                system: "SV".into(),
                start: a,
                end: b,
                pipe_type: "PE100V".into(),
                nominal_mm: 32.0,
                outer_mm: 32.0,
                inner_mm: 26.0,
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

    fn table(pipe: ElementId, name: &str, rows: &[(&str, u32)]) -> OutsideBuilding {
        OutsideBuilding {
            pipe: Some(pipe),
            name: name.into(),
            fixtures: rows
                .iter()
                .map(|(r, n)| OutsideFixture {
                    rule: r.to_string(),
                    count: *n,
                })
                .collect(),
        }
    }

    #[test]
    fn the_connection_carries_both_buildings_behind_a_shaft_with_two_meters() {
        let mut m = creabim_core::Model::new();
        let lv = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let level = lv.id;
        Transaction::new("t").insert(lv).apply(&mut m).unwrap();
        let shaft = creabim_core::catalogue::site::water_meter_shaft_two();
        let (tx, _) = creabim_core::objects::place(&m, &shaft, level, DVec2::new(5.0, 0.0), 0.0);
        tx.apply(&mut m).unwrap();
        let ms = servicepart::meters(&m);
        assert_eq!(ms.len(), 1);
        let s = &ms[0];
        assert_eq!(s.outlets.len(), 2);
        // the main to the shaft's way in; out of each meter a site pipe to
        // a building not drawn
        let main = pipe(level, s.inlet - DVec3::X * 8.0, s.inlet);
        let a = pipe(level, s.outlets[0], s.outlets[0] + DVec3::X * 10.0);
        let b = pipe(
            level,
            s.outlets[1],
            s.outlets[1] + DVec3::new(10.0, 8.0, 0.0),
        );
        let (ida, idb, idm) = (a.id, b.id, main.id);
        Transaction::new("pipes")
            .insert(main)
            .insert(a)
            .insert(b)
            .apply(&mut m)
            .unwrap();
        let parts = servicepart::parts(&m);
        assert_eq!(parts[&idm], ServicePart::Connection);
        assert_eq!(parts[&ida], ServicePart::Site);
        assert_eq!(parts[&idb], ServicePart::Site);

        let set = Settings::default();
        let mut n = net::build(&m, "SV", &set).unwrap();
        assert!(n.unreached.is_empty(), "the meters join the network");
        let mut open = open_site_pipes(&m, &n);
        open.sort();
        let mut want = vec![ida, idb];
        want.sort();
        assert_eq!(open, want);
        let outside = [
            table(
                ida,
                "Building 1",
                &[("Umývadlo", 2), ("WC s nádržkou", 2), ("Sprcha", 1)],
            ),
            table(idb, "Building 2", &[("Kuchynský drez", 1), ("Vaňa", 1)]),
        ];
        attach(&mut n, &set, &outside);
        assert!(n.open_ends.is_empty());
        let r = crate::water(&set, &mut n.net, SystemKind::ColdWater, true, None);
        assert!(r.root_flow_ls > 0.0);
        let sum = summary(&m, &mut n).unwrap();
        let lu = outside[0].sum_lu(&set) + outside[1].sum_lu(&set);
        assert!((sum.sum_lu - lu).abs() < 1e-9, "{} vs {lu}", sum.sum_lu);
        assert_eq!(sum.fixtures, 7);
        assert_eq!(sum.pipes, vec![idm]);
        assert_eq!(sum.meters.len(), 2);
        let ml: f64 = sum.meters.iter().map(|x| x.sum_lu).sum();
        assert!((ml - lu).abs() < 1e-9);
        // the connection's flow is of all of them at once, less than the
        // two meters' flows added (not all run together)
        let both: f64 = sum.meters.iter().map(|x| x.flow_ls).sum();
        assert!(
            sum.flow_ls < both && sum.flow_ls >= sum.meters[0].flow_ls.max(sum.meters[1].flow_ls)
        );
        let d = sum.proposed.unwrap().nominal_mm;
        assert!(!meter_dn(d).is_empty(), "D {d}");

        // by STN 73 6655 in dwellings: √Σ(qA²·n) of both buildings
        let stn = Settings {
            water: crate::settings::WaterSettings {
                method: crate::peak_flow::PeakFlowMethod::Stn736655,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut n = net::build(&m, "SV", &stn).unwrap();
        attach(&mut n, &stn, &outside);
        crate::water(&stn, &mut n.net, SystemKind::ColdWater, true, None);
        let sum = summary(&m, &mut n).unwrap();
        let sq: f64 = outside
            .iter()
            .flat_map(|b| &b.fixtures)
            .map(|f| {
                let q = stn
                    .fixtures
                    .iter()
                    .find(|r| r.name == f.rule)
                    .unwrap()
                    .qa_stn;
                q * q * f.count as f64
            })
            .sum();
        assert!(
            (sum.flow_ls - sq.sqrt()).abs() < 1e-9,
            "{} vs {}",
            sum.flow_ls,
            sq.sqrt()
        );
    }

    #[test]
    fn by_stn_736655_the_connection_takes_all_the_fixtures_qa_together() {
        let set = Settings {
            water: crate::settings::WaterSettings {
                method: crate::peak_flow::PeakFlowMethod::Stn736655,
                ..Default::default()
            },
            ..Default::default()
        };
        let a = table(ElementId::new(), "A", &[("Umývadlo", 2), ("Sprcha", 1)]);
        let qa = |r: &str| set.fixtures.iter().find(|x| x.name == r).unwrap().qa_stn;
        let want = 2.0 * qa("Umývadlo") + qa("Sprcha");
        assert!((a.sum_qa_stn(&set) - want).abs() < 1e-12);
    }

    #[test]
    fn the_meter_sizes_follow_tp_bvs() {
        assert_eq!(meter_dn(25.0), &[15]);
        assert_eq!(meter_dn(32.0), &[20]);
        assert_eq!(meter_dn(50.0), &[25, 20]);
        assert_eq!(meter_dn(63.0), &[40, 25, 20]);
        assert!(meter_dn(75.0).is_empty());
    }
}
