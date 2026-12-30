//! The plumbing's site plan (ZTI, gas with it; George 2026-12-30:
//! "potrebujem vytvárať aj výkres situácie pre časť ZTI (je to aj s
//! plynom) … zo situácie pre ASR, ale bez kótovania"): the architect's
//! site plan once more as a view of the plumbing's, so its own dimensions
//! are its alone, and its legend as the office's ZTI-01 has it: the
//! public networks, the connections, the site's own pipes and the
//! objects on them (shafts, the gas cabinet, soakaways), each group
//! under its heading, then the note and ±0,000. The sheet is made by
//! [`crate::docset::zti_site_sheet`].

use crate::joinerylist::wrap;
use crate::paper::Anchor;
use crate::plan::PlanItem;
use crate::profiledetail::{chambers, lines, nearest};
use crate::serviceslegend::{net_sample, site_symbol, symbol_tall, SiteRow, LINE, SAMPLE, TEXT};
use creabim_core::objects::{type_of, ObjectCategory};
use creabim_core::utility::{NetFamily, NetKind, NetState, SiteMark, UtilityLine};
use creabim_core::viewmodes::Trade;
use creabim_core::words::tr;
use creabim_core::{Element, ElementId, ElementKind, Model, View, ViewKind};
use creabim_services::servicepart::{self, ServicePart};
use glam::{DVec2, DVec3};
use std::collections::HashSet;

/// How near two pipes' ends are to be joined, m.
const JOIN: f64 = 0.03;
/// How far from the public main a connection's pipe may stop, m (as the
/// long profiles take it).
const NEAR_MAIN: f64 = 5.0;
/// How far from it the end of a line drawn in the site plan may be, m.
const NEAR_LINE: f64 = 1.0;
/// Where an object's words start after its abbreviation, mm.
const ABBREVIATION: f64 = 14.0;

/// Is `v` the plumbing's site plan?
pub fn is_plan(v: &View) -> bool {
    matches!(v.kind, ViewKind::Plan { .. })
        && v.graphics.range.is_site()
        && v.trade == Some(Trade::Plumbing)
}

/// Is `v` the legend of the plumbing's site plan?
pub fn is_legend(v: &View) -> bool {
    v.site_legend && v.trade == Some(Trade::Plumbing)
}

/// The groups of the legend, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Public,
    ExistingConnection,
    ProposedConnection,
    /// What the designer lays on the plot behind the connections.
    Site,
    Cancelled,
}

impl Group {
    fn heading(self) -> &'static str {
        match self {
            Group::Public => "Public utility networks",
            Group::ExistingConnection => "Existing service connections",
            Group::ProposedConnection => "Proposed service connections",
            Group::Site => "Proposed pipes and lines on the plot",
            Group::Cancelled => "Networks to be removed",
        }
    }
}

/// A network's row of the legend.
#[derive(Clone, Debug, PartialEq)]
pub struct NetRow {
    pub group: Group,
    pub net: UtilityLine,
    /// The falls of the drains laid in the model, %: the least and the
    /// greatest.
    pub fall: Option<(f64, f64)>,
    /// A gas connection off a main of another pressure than its line is
    /// drawn with: the row tells no pressure.
    any_pressure: bool,
}

impl NetRow {
    /// The key of the designer's own words ([`View::row_texts`]).
    pub fn key(&self) -> String {
        match self.group {
            // the same line behind the shaft is another row
            Group::ProposedConnection => format!("{}|Connection", self.net.key()),
            _ => self.net.key(),
        }
    }

    /// The usual words: "Areálový rozvod vody PE 100 32x3".
    pub fn usual(&self) -> String {
        let n = &self.net;
        let kind = match n.kind {
            NetKind::GasLow | NetKind::GasMedium | NetKind::GasHigh if self.any_pressure => {
                NetKind::GasAny
            }
            k => k,
        };
        let mut s = match self.group {
            Group::Cancelled => tr(n.kind.label()),
            g => words(g, kind).map_or_else(|| tr(n.kind.label()), tr),
        };
        if !n.note.trim().is_empty() {
            s = format!("{s} {}", n.note.trim());
        }
        if let Some((lo, hi)) = self.fall {
            let pct = |v: f64| format!("{v:.1}").trim_end_matches(".0").replace('.', ",");
            let (lo, hi) = (pct(lo), pct(hi));
            s = if lo == hi {
                format!("{s}, {} {lo} %", tr("fall"))
            } else {
                format!("{s}, {} {lo} – {hi} %", tr("fall"))
            };
        }
        s
    }
}

/// What the office calls a network in this legend; none for one it has
/// no words for (its kind's name then).
fn words(g: Group, k: NetKind) -> Option<&'static str> {
    use NetKind as K;
    let i = match g {
        Group::Public => 0,
        Group::ExistingConnection | Group::ProposedConnection => 1,
        Group::Site => 2,
        Group::Cancelled => return None,
    };
    let row: [&'static str; 3] = match k {
        K::Water | K::WaterAny => [
            "Public water main",
            "Water service connection",
            "Water pipe on the plot",
        ],
        K::FoulSewer => [
            "Public foul sewer",
            "Sewer connection - gravity, foul",
            "Gravity foul drain on the plot",
        ],
        K::StormSewer => [
            "Public storm sewer",
            "Sewer connection - gravity, rainwater",
            "Gravity rainwater drain on the plot",
        ],
        K::CombinedSewer => [
            "Public combined sewer",
            "Sewer connection - gravity, combined",
            "Gravity combined drain on the plot",
        ],
        K::GasAny => ["Public gas main", "Gas connection", "Gas pipe on the plot"],
        K::GasLow => [
            "Public gas main, low pressure",
            "Gas connection, low pressure",
            "Gas pipe on the plot, low pressure",
        ],
        K::GasMedium => [
            "Public gas main, medium pressure",
            "Gas connection, medium pressure",
            "Gas pipe on the plot, medium pressure",
        ],
        K::PowerLow => [
            "Power line - low voltage",
            "Power connection - low voltage",
            "Power line on the plot - low voltage",
        ],
        K::PowerHigh => [
            "Power line - high voltage",
            "Power connection - high voltage",
            "Power line on the plot - high voltage",
        ],
        _ => return None,
    };
    Some(row[i])
}

/// Networks that join one another: a foul connection a combined sewer, a
/// gas connection a main of any pressure.
fn joins(a: NetKind, b: NetKind) -> bool {
    use NetFamily as F;
    let class = |k: NetKind| match k.family() {
        F::Storm | F::OtherSewer | F::Drainage => F::Foul,
        f => f,
    };
    class(a) == class(b)
}

/// The networks the site plan draws, as this legend groups them, each
/// kind, state, group and note once.
pub fn networks(model: &Model) -> Vec<NetRow> {
    let drawn = lines(model);
    let mains: Vec<&(UtilityLine, Vec<DVec2>)> = drawn
        .iter()
        .filter(|(n, _)| n.state == NetState::Existing)
        .collect();
    // the public main of `k`'s kind within `reach` of `p`
    let main_at = |k: NetKind, p: DVec2, reach: f64| {
        mains
            .iter()
            .filter(|(n, _)| joins(n.kind, k))
            .map(|(n, pts)| (n.kind, nearest(pts, p).1))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    };
    let mut rows: Vec<NetRow> = vec![];
    let mut add = |group: Group, net: &UtilityLine, fall: Option<f64>, main: Option<NetKind>| {
        // the depth is the long profile's, no row of its own
        let net = UtilityLine {
            depth: None,
            ..net.clone()
        };
        let any_pressure =
            net.kind.family() == NetFamily::Gas && main.is_some_and(|m| m != net.kind);
        let row = match rows.iter().position(|r| r.group == group && r.net == net) {
            Some(i) => &mut rows[i],
            None => {
                rows.push(NetRow {
                    group,
                    net,
                    fall: None,
                    any_pressure: false,
                });
                rows.last_mut().unwrap()
            }
        };
        row.any_pressure |= any_pressure;
        if let Some(f) = fall {
            row.fall = Some(row.fall.map_or((f, f), |(lo, hi)| (lo.min(f), hi.max(f))));
        }
    };
    for (n, pts) in &drawn {
        let near = pts
            .first()
            .into_iter()
            .chain(pts.last())
            .find_map(|p| main_at(n.kind, *p, NEAR_LINE));
        let group = match n.state {
            NetState::Existing => Group::Public,
            NetState::ExistingConnection => Group::ExistingConnection,
            NetState::Cancelled => Group::Cancelled,
            NetState::Proposed if near.is_some() => Group::ProposedConnection,
            NetState::Proposed => Group::Site,
        };
        add(group, n, None, None);
    }
    // the pipes laid in the ground
    struct Run {
        id: ElementId,
        net: UtilityLine,
        ends: [DVec3; 2],
    }
    let runs: Vec<Run> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Pipe(p) = &e.kind else {
                return None;
            };
            let mut net = crate::netlines::ground_net(model, e.id)?;
            // the drain by its material, not by its maker
            net.note = net.note.replace("Wavin KG", "PVC-U");
            let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
            Some(Run {
                id: e.id,
                net,
                ends: [p.start + z, p.end + z],
            })
        })
        .collect();
    let water = servicepart::parts(model);
    let mut connection: HashSet<ElementId> = runs
        .iter()
        .filter(|r| water.get(&r.id) == Some(&ServicePart::Connection))
        .map(|r| r.id)
        .collect();
    // a sewer's or a gas pipe's: from its free end by the public main up
    // to the first inspection chamber, or the gas cabinet
    let mut stops: Vec<(DVec2, f64)> = chambers(model)
        .into_iter()
        .map(|(_, c, r)| (c, r + 0.35))
        .collect();
    stops.extend(model.iter().filter_map(|e| {
        let ElementKind::Object(o) = &e.kind else {
            return None;
        };
        let t = type_of(model, e)?;
        t.catalogue
            .as_deref()?
            .contains("site-gas-meter-box")
            .then(|| {
                let (lo, hi) = t.bounds();
                (o.position, lo.length().max(hi.length()) + 0.35)
            })
    }));
    let stopped = |q: DVec3| stops.iter().any(|(c, r)| c.distance(q.truncate()) <= *r);
    let mut off_main: std::collections::HashMap<ElementId, NetKind> = Default::default();
    for (i, r) in runs.iter().enumerate() {
        if water.contains_key(&r.id) {
            continue;
        }
        for q in r.ends {
            let free = !runs
                .iter()
                .enumerate()
                .any(|(j, o)| j != i && o.ends.iter().any(|e| e.distance(q) < JOIN));
            if !free || stopped(q) {
                continue;
            }
            let Some(main) = main_at(r.net.kind, q.truncate(), NEAR_MAIN) else {
                continue;
            };
            let mut todo = vec![i];
            let mut seen = HashSet::from([i]);
            while let Some(k) = todo.pop() {
                connection.insert(runs[k].id);
                off_main.insert(runs[k].id, main);
                for e in runs[k].ends.into_iter().filter(|e| !stopped(*e)) {
                    for (j, o) in runs.iter().enumerate() {
                        if joins(o.net.kind, r.net.kind)
                            && o.ends.iter().any(|x| x.distance(e) < JOIN)
                            && seen.insert(j)
                        {
                            todo.push(j);
                        }
                    }
                }
            }
        }
    }
    for r in &runs {
        let run = r.ends[0].truncate().distance(r.ends[1].truncate());
        let fall = (r.ends[0].z - r.ends[1].z).abs() / run.max(1e-9) * 100.0;
        // the risers and the short bends tell no fall
        let fall = (r.net.kind.flows() && run > 0.3 && fall < 50.0).then_some(fall);
        // a riser alone draws no line in the site plan
        if run < 1e-3 {
            continue;
        }
        let group = if connection.contains(&r.id) {
            Group::ProposedConnection
        } else {
            Group::Site
        };
        add(group, &r.net, fall, off_main.get(&r.id).copied());
    }
    // the office's order: power, gas, water, sewers
    let rank = |k: NetKind| match k.family() {
        NetFamily::Power => 0,
        NetFamily::Gas => 1,
        NetFamily::Water => 2,
        NetFamily::Foul => 3,
        NetFamily::Storm => 4,
        NetFamily::OtherSewer | NetFamily::Drainage => 5,
        _ => 6,
    };
    rows.sort_by(|a, b| {
        (a.group, rank(a.net.kind), a.net.kind.norm(), &a.net.note).cmp(&(
            b.group,
            rank(b.net.kind),
            b.net.kind.norm(),
            &b.net.note,
        ))
    });
    rows
}

/// Is a network of the plumbing's or the gas's?
fn is_ours(k: NetKind) -> bool {
    matches!(
        k.family(),
        NetFamily::Water
            | NetFamily::Foul
            | NetFamily::Storm
            | NetFamily::OtherSewer
            | NetFamily::Drainage
            | NetFamily::Gas
    )
}

/// An object's row: its key among the designer's own words, its
/// abbreviation, its symbol and the usual words.
pub struct ObjectRow {
    pub key: String,
    pub abbreviation: String,
    pub row: SiteRow,
}

/// What an object of the catalogue is, without its maker (George
/// 2026-12-15: no maker's name in what is printed).
fn object_words(catalogue: &str, existing: bool) -> Option<String> {
    let k = catalogue.trim_start_matches("starter/");
    let of = |a: &str, b: &str| tr(if existing { b } else { a });
    if let Some((t, _)) = creabim_core::catalogue::cesspit::of_key(catalogue) {
        return Some(format!(
            "{}, {} m³",
            of("Proposed watertight cesspit", "Existing watertight cesspit"),
            t.volume_text()
        ));
    }
    if let Some(w) = creabim_core::catalogue::soakwell::of_key(catalogue) {
        return Some(tr(&creabim_core::catalogue::soakwell::legend(&w, existing)));
    }
    let blocks = |rest: &str| -> Option<String> {
        // "60-4x2x2-fs300": the block's height, cm, and how many
        let mut p = rest.split('-');
        let h: f64 = p.next()?.parse().ok()?;
        let n: Vec<f64> = p
            .next()?
            .split('x')
            .filter_map(|x| x.parse().ok())
            .collect();
        let [a, b, c] = n[..] else { return None };
        let m = |v: f64| format!("{v:.1}").replace('.', ",");
        let s = creabim_core::catalogue::soakaway::BLOCK;
        Some(format!(
            "{} × {} × {} m",
            m(a * s),
            m(b * s),
            m(c * h / 100.0)
        ))
    };
    let sized = |words: String, rest: &str| match blocks(rest) {
        Some(d) => format!("{words} {d}"),
        None => words,
    };
    Some(match k {
        "site-water-meter-shaft" | "site-water-meter-shaft-2" => of(
            "Proposed water meter shaft with the billing meter",
            "Existing water meter shaft with the proposed billing meter",
        ),
        "site-tegra-425" | "site-tegra-600" => of(
            "Proposed PP sewer inspection chamber, diameter {d} mm, its cover level with the finished ground",
            "Existing PP sewer inspection chamber, diameter {d} mm, its cover level with the finished ground",
        )
        .replace("{d}", k.trim_start_matches("site-tegra-")),
        "site-pumping-shaft-laura-l" => of(
            "Proposed domestic sewage pumping shaft",
            "Existing domestic sewage pumping shaft",
        ),
        "site-gas-meter-box" => of(
            "Proposed gas pressure regulator, billing gas meter + HUP",
            "Existing gas pressure regulator, billing gas meter + HUP",
        ),
        k if k.starts_with("site-soakaway-") => sized(
            of(
                "Proposed rainwater soakaway of plastic infiltration blocks",
                "Existing rainwater soakaway of plastic infiltration blocks",
            ),
            k.trim_start_matches("site-soakaway-"),
        ),
        k if k.starts_with("site-retention-") => sized(
            of(
                "Proposed rainwater retention tank of plastic blocks",
                "Existing rainwater retention tank of plastic blocks",
            ),
            k.trim_start_matches("site-retention-"),
        ),
        _ => return None,
    })
}

/// The objects on the connections the site plan `plan` draws: the
/// water's, the sewers' and the gas's, each type once, proposed and
/// existing apart. One of the designer's own (a soakaway well) by its
/// name.
pub fn objects(model: &Model, plan: Option<ElementId>) -> Vec<ObjectRow> {
    let mut out: Vec<ObjectRow> = vec![];
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        let Some(t) = type_of(model, e).filter(|t| t.category == ObjectCategory::Site) else {
            continue;
        };
        if plan.is_some_and(|p| !crate::siteobjects::shown(model, e, p)) {
            continue;
        }
        let net = crate::siteobjects::network(model, e);
        if net.is_some_and(|n| !is_ours(n)) {
            continue;
        }
        let name = type_name(model, e);
        let catalogue = t.catalogue.as_deref().unwrap_or(&name);
        let state = if o.existing { "Existing" } else { "Proposed" };
        let key = format!("{catalogue}|{state}");
        if out.iter().any(|r| r.key == key) {
            continue;
        }
        let line = object_words(catalogue, o.existing).unwrap_or_else(|| {
            let words = if o.existing {
                "Existing object on the plot: {name}"
            } else {
                "Proposed object on the plot: {name}"
            };
            tr(words).replace("{name}", &tr(&name))
        });
        out.push(ObjectRow {
            key,
            abbreviation: crate::siteobjects::abbreviation(model, e)
                .unwrap_or_default()
                .to_string(),
            row: SiteRow {
                symbol: t.plan_symbol(),
                line,
                rgb: net.map(|k| k.rgb()),
                weight: crate::siteobjects::weight(e),
            },
        });
    }
    out
}

/// The name of an object's type, else its own.
fn type_name(model: &Model, e: &Element) -> String {
    e.of_type
        .as_ref()
        .and_then(|r| model.get(r.id))
        .map_or(&e.name, |t| &t.name)
        .trim()
        .to_string()
}

/// The point symbols of the water's, the sewers' and the gas's networks
/// placed in the site plan (a hydrant, a manhole); the lamps and the
/// entrances are not on this legend.
fn marks(model: &Model) -> Vec<SiteMark> {
    use SiteMark as M;
    crate::serviceslegend::site_marks(model)
        .into_iter()
        .filter(|m| {
            !matches!(
                m,
                M::LampOnMast
                    | M::LampOnBuilding
                    | M::FestiveOnMast
                    | M::FestiveOnBuilding
                    | M::FestiveOnPlinth
                    | M::EntryBuilding
                    | M::EntryPlot
            )
        })
        .collect()
}

/// The rows of the legend whose words the designer may write anew: each
/// one's key and usual words.
pub fn texts(model: &Model, legend: ElementId) -> Vec<(String, String)> {
    let plan = crate::serviceslegend::site_plan_of(model, legend);
    networks(model)
        .into_iter()
        .map(|r| (r.key(), r.usual()))
        .chain(
            objects(model, plan)
                .into_iter()
                .map(|o| (o.key, o.row.line)),
        )
        .collect()
}

/// The legend's rows from `y` down, its words from `ind`, `tw` wide; the
/// next row's top.
pub fn rows(
    model: &Model,
    view: ElementId,
    items: &mut Vec<PlanItem>,
    mut y: f64,
    ind: f64,
    tw: f64,
) -> f64 {
    let own = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v.row_texts.clone(),
        _ => Default::default(),
    };
    let said = |key: &str, usual: String| {
        own.get(key)
            .map(|t| t.trim())
            .filter(|t| !t.is_empty())
            .map_or(usual, str::to_string)
    };
    let text = |items: &mut Vec<PlanItem>, at: DVec2, t: &str, size: f64, rgb| {
        items.push(PlanItem::Text {
            id: view,
            at,
            text: t.to_string(),
            size,
            align: Anchor::Start,
            mm: 1.0,
            rgb,
            bold: false,
        })
    };
    // a group's heading after its small ring, as the office's legend
    let heading = |items: &mut Vec<PlanItem>, y: &mut f64, t: &str| {
        let c = DVec2::new(1.0, *y - LINE / 2.0);
        items.push(PlanItem::Curve {
            id: view,
            points: (0..=24)
                .map(|i| c + DVec2::from_angle(i as f64 / 24.0 * std::f64::consts::TAU) * 0.8)
                .collect(),
            rgb: [0.0; 3],
            dashed: false,
            width: 0.0,
        });
        text(
            items,
            DVec2::new(4.0, *y - LINE / 2.0),
            &tr(t),
            TEXT + 0.4,
            None,
        );
        *y -= LINE + 1.8;
    };
    let nets = networks(model);
    let mut group = None;
    for r in &nets {
        if group != Some(r.group) {
            if group.is_some() {
                y -= 1.5;
            }
            group = Some(r.group);
            heading(items, &mut y, r.group.heading());
        }
        net_sample(items, view, &r.net, DVec2::new(0.0, y - LINE / 2.0), SAMPLE);
        for l in wrap(&said(&r.key(), r.usual()), tw, TEXT) {
            text(items, DVec2::new(ind, y - LINE / 2.0), &l, TEXT, None);
            y -= LINE;
        }
        y -= 1.0;
    }
    let plan = crate::serviceslegend::site_plan_of(model, view);
    let placed = objects(model, plan);
    let marks = marks(model);
    if !placed.is_empty() || !marks.is_empty() {
        if group.is_some() {
            y -= 1.5;
        }
        heading(items, &mut y, "Objects on the connections");
        for o in &placed {
            let dx = if o.abbreviation.is_empty() {
                0.0
            } else {
                ABBREVIATION
            };
            let lines = wrap(&said(&o.key, o.row.line.clone()), tw - dx, TEXT);
            let words = lines.len() as f64 * LINE;
            let tall = words.max(symbol_tall(&o.row));
            site_symbol(items, view, &o.row, y - tall / 2.0);
            let mut ty = y - (tall - words) / 2.0;
            if dx > 0.0 {
                let at = DVec2::new(ind, ty - LINE / 2.0);
                text(items, at, &o.abbreviation, TEXT + 0.3, o.row.rgb);
            }
            for l in lines {
                text(items, DVec2::new(ind + dx, ty - LINE / 2.0), &l, TEXT, None);
                ty -= LINE;
            }
            y -= tall + 1.5;
        }
        for m in &marks {
            y = crate::serviceslegend::mark_row(items, view, *m, y, ind, tw);
        }
    }
    if nets.is_empty() && placed.is_empty() && marks.is_empty() {
        text(
            items,
            DVec2::new(0.0, y - LINE / 2.0),
            &tr("No networks or objects on them in the site plan yet."),
            TEXT,
            None,
        );
        y -= LINE;
    }
    y - 3.0
}

/// The legend's usual notes.
pub fn notes() -> Vec<String> {
    vec![tr(
        "Before the works, the position of the existing utility networks must be verified!",
    )]
}
