//! Foul drainage by STN 73 6760 (Kanalizácia v budovách, 2009): what is
//! a stack and what a fixture's drop, which pipes are collectors, and the
//! rules the drain calculation checks besides its sizes (George
//! 2026-12-11: "oprav a dopln kontroly a zasady z normy").
//!
//! The norm's values are the user's licensed copy: they come from the
//! norm tables (Správa › Tabuľky noriem, the files in `pbs/`), never from
//! the program. Without the tables the calculation goes on as before and
//! these checks are left out.

use creabim_core::fireparams::{self, ParamTable};
use creabim_core::mep::SystemKind;
use creabim_core::{Element, ElementId, ElementKind, Model};
use glam::{DVec2, DVec3};

/// Tab. 6: unvented connecting pipes, rows `length_m`, `bends_over_67`,
/// `drop_m`, `slope_pct`, columns `recommended`, `maximum`.
pub const UNVENTED: &str = "drain_unvented_branch";
/// Tab. 5: the least DN of an unvented connecting pipe, rows by what it
/// takes, column `dn`.
pub const MIN_DN_BRANCH: &str = "drain_min_dn_unvented_branch";
/// Tab. 7: the least DN of a stack, rows by what it takes, column `dn`.
pub const MIN_DN_STACK: &str = "drain_min_dn_stack";
/// Tab. 8: WCs a stack may take, columns `dn`, `main_vent`,
/// `secondary_vent`.
pub const WC_PER_STACK: &str = "drain_wc_per_stack";
/// Tab. 13: Qmax and v of collectors at 70 % filling, columns
/// `slope_pct`, `q70`, `v70`, `q90`... by DN.
pub const COLLECTOR: &str = "drain_collector_capacity";
/// The single values of the clauses, columns `key`, `value`.
pub const RULES: &str = "drain_collector_rules";
/// Tab. 14: the farthest cleanouts may be apart on a collector, columns
/// `key`, `dn_max`, `m`.
pub const CLEANOUT: &str = "drain_cleanout_spacing";

/// One slope's row of tab. 13: the slope (a fraction) and each DN's
/// (DN, Qmax l/s, v m/s).
pub type CapacityRow = (f64, Vec<(f64, f64, f64)>);

/// The norm's values the calculation and the checks use, read from the
/// tables; each none where its table or row is missing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrainNorm {
    /// Collectors (zvodové potrubie, čl. 6.5.1.3, tab. 13): by slope (as
    /// a fraction), each DN's Qmax l/s and v m/s at 70 % filling.
    pub capacity: Vec<CapacityRow>,
    pub collector_fill: Option<f64>,
    pub collector_v: Option<(f64, f64)>,
    pub collector_min_dn: Option<f64>,
    pub collector_min_dn_ground: Option<f64>,
    /// The least fall of a collector up to DN 200 (čl. 6.5.2.2), a
    /// fraction.
    pub collector_min_slope: Option<f64>,
    /// The most a collector's elbows may turn (čl. 6.5.2.3), degrees.
    pub collector_max_bend: Option<f64>,
    /// Tab. 6, recommended and maximum.
    pub branch_length: Option<(f64, f64)>,
    pub branch_bends: Option<(f64, f64)>,
    pub branch_drop: Option<(f64, f64)>,
    /// The recommended fall and the least one, fractions.
    pub branch_slope: Option<(f64, f64)>,
    /// Tab. 5: the least DN of an unvented connecting pipe, by row key
    /// (`urinal`, `wash_trough_or_fountain`, `more_than_one_fixture`…).
    pub branch_min_dn: Vec<(String, f64)>,
    /// Tab. 7: a stack taking baths, sinks, urinals (a dwelling's).
    pub stack_min_dn: Option<f64>,
    /// Tab. 8: DN, WCs with a main vent.
    pub wc_per_stack: Vec<(f64, f64)>,
    /// Tab. 14: up to DN, the most metres between cleanouts (foul water).
    pub cleanout: Vec<(f64, f64)>,
    /// Čl. 6.4.3.4: a vent's mouth this far from windows and doors, m,
    /// else this much over their top.
    pub vent_from_openings: Option<f64>,
    pub vent_above_opening: Option<f64>,
    /// Čl. 9.4: a condensate's connecting pipe, its least DN and fall (a
    /// fraction).
    pub condensate_min_dn: Option<f64>,
    pub condensate_min_slope: Option<f64>,
    /// Where it is from, for the window: "STN 73 6760, apríl 2009".
    pub source: String,
}

fn num(t: &ParamTable, key: &str, col: &str) -> Option<f64> {
    fireparams::number(t.cell(key, col))
}

impl DrainNorm {
    /// The values of `tables` (a project's and the application's
    /// together, see [`fireparams::effective`]).
    pub fn from_tables(tables: &[ParamTable]) -> Self {
        let find = |id: &str| tables.iter().find(|t| t.id == id);
        let mut n = DrainNorm::default();
        if let Some(t) = find(COLLECTOR) {
            n.source = format!("{}, {}", t.norm, t.edition);
            let dns: Vec<(f64, usize, usize)> = t
                .columns
                .iter()
                .enumerate()
                .filter_map(|(i, c)| {
                    let dn: f64 = c.strip_prefix('q')?.parse().ok()?;
                    let v = t.column(&format!("v{}", c.strip_prefix('q')?))?;
                    Some((dn, i, v))
                })
                .collect();
            for r in &t.rows {
                let Some(slope) = r.first().and_then(|s| fireparams::number(s)) else {
                    continue;
                };
                let row: Vec<(f64, f64, f64)> = dns
                    .iter()
                    .filter_map(|&(dn, q, v)| {
                        Some((
                            dn,
                            fireparams::number(r.get(q)?)?,
                            fireparams::number(r.get(v)?)?,
                        ))
                    })
                    .collect();
                n.capacity.push((slope / 100.0, row));
            }
            n.capacity.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        if let Some(t) = find(RULES) {
            let v = |k: &str| num(t, k, "value");
            n.collector_fill = v("collector_fill");
            n.collector_v = v("collector_v_min_ms").zip(v("collector_v_max_ms"));
            n.collector_min_dn = v("collector_min_dn");
            n.collector_min_dn_ground = v("collector_min_dn_ground");
            n.collector_min_slope = v("collector_min_slope_pct_le_dn200").map(|s| s / 100.0);
            n.collector_max_bend = v("collector_max_bend_deg");
            n.vent_from_openings = v("vent_from_openings_min_m");
            n.vent_above_opening = v("vent_above_opening_if_closer_m");
            n.condensate_min_dn = v("condensate_min_dn");
            n.condensate_min_slope = v("condensate_min_slope_pct").map(|s| s / 100.0);
        }
        if let Some(t) = find(UNVENTED) {
            let pair = |k: &str| num(t, k, "recommended").zip(num(t, k, "maximum"));
            n.branch_length = pair("length_m");
            n.branch_bends = pair("bends_over_67");
            n.branch_drop = pair("drop_m");
            n.branch_slope = pair("slope_pct").map(|(a, b)| (a / 100.0, b / 100.0));
        }
        if let Some(t) = find(MIN_DN_BRANCH) {
            n.branch_min_dn = t
                .rows
                .iter()
                .filter_map(|r| Some((r.first()?.clone(), num(t, r.first()?, "dn")?)))
                .collect();
        }
        if let Some(t) = find(MIN_DN_STACK) {
            n.stack_min_dn = num(t, "urinals_baths_dwelling_sinks_tech", "dn");
        }
        if let Some(t) = find(WC_PER_STACK) {
            let (Some(d), Some(m)) = (t.column("dn"), t.column("main_vent")) else {
                return n;
            };
            n.wc_per_stack = t
                .rows
                .iter()
                .filter_map(|r| {
                    Some((
                        fireparams::number(r.get(d)?)?,
                        fireparams::number(r.get(m)?)?,
                    ))
                })
                .collect();
        }
        if let Some(t) = find(CLEANOUT) {
            for key in ["any", "foul_100_300"] {
                if let Some(x) = num(t, key, "dn_max").zip(num(t, key, "m")) {
                    n.cleanout.push(x);
                }
            }
            n.cleanout.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        n
    }

    /// The values for `model`: its own tables over the application's.
    pub fn of(model: &Model) -> Self {
        let own = model
            .project_info()
            .map(|(_, p)| p.fire_params.clone())
            .unwrap_or_default();
        Self::from_tables(&fireparams::effective(&own))
    }

    /// Tab. 5: the DN of row `key`, none without it.
    pub fn branch_dn(&self, key: &str) -> Option<f64> {
        self.branch_min_dn
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, d)| *d)
    }

    /// Tab. 5: the least DN of an unvented connecting pipe taking
    /// `fixtures` fixtures, `urinals` of them urinals; 0 where the table
    /// asks nothing (each fixture's own row is [`branch_key`]'s).
    pub fn branch_min_for(&self, fixtures: usize, urinals: usize) -> f64 {
        let mut dn = 0.0f64;
        let mut by = |ok: bool, key: &str| {
            if ok {
                dn = dn.max(self.branch_dn(key).unwrap_or(0.0));
            }
        };
        by(fixtures > 1, "more_than_one_fixture");
        by(urinals > 1, "two_or_more_urinals");
        by(urinals > 6, "more_than_6_urinals");
        dn
    }

    /// Any of the norm's tables is there.
    pub fn known(&self) -> bool {
        !self.capacity.is_empty()
            || self.collector_fill.is_some()
            || self.branch_slope.is_some()
            || self.stack_min_dn.is_some()
            || !self.branch_min_dn.is_empty()
    }

    /// What a collector of `dn` carries at `slope` (a fraction) filled
    /// 70 %, l/s, and its velocity, m/s (tab. 13): between the table's
    /// slopes along a line, over its steepest as at the steepest (on the
    /// safe side), none under its flattest (too flat) or for a DN the
    /// table has no column of (too small).
    pub fn collector_capacity(&self, dn: f64, slope: f64) -> Option<(f64, f64)> {
        let at = |row: &Vec<(f64, f64, f64)>| {
            row.iter()
                .find(|x| (x.0 - dn).abs() < 1e-6)
                .map(|x| (x.1, x.2))
        };
        let first = self.capacity.first()?;
        if slope + 1e-9 < first.0 {
            return None;
        }
        let mut lo = first;
        for r in &self.capacity {
            if r.0 <= slope + 1e-9 {
                lo = r;
            } else {
                let (a, b) = (at(&lo.1)?, at(&r.1)?);
                let f = (slope - lo.0) / (r.0 - lo.0);
                return Some((a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f));
            }
        }
        at(&lo.1)
    }

    /// The most metres between cleanouts on a collector of `dn` (tab. 14).
    pub fn cleanout_spacing(&self, dn: f64) -> Option<f64> {
        self.cleanout
            .iter()
            .find(|x| dn <= x.0 + 1e-6)
            .or(self.cleanout.last())
            .map(|x| x.1)
    }

    /// The WCs a stack of `dn` with a main vent may take (tab. 8).
    pub fn wcs_allowed(&self, dn: f64) -> Option<f64> {
        self.wc_per_stack
            .iter()
            .filter(|x| x.0 <= dn + 1e-6)
            .map(|x| x.1)
            .fold(None, |a, b| Some(a.map_or(b, |a: f64| a.max(b))))
    }
}

/// The model's heights of a pipe's ends, m.
fn ends(model: &Model, p: &creabim_core::mep::Pipe) -> (DVec3, DVec3) {
    let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
    (p.start + z, p.end + z)
}

/// The levels with rooms (the storeys), their elevations from the lowest
/// up; every level where the model has no rooms.
pub fn storey_floors(model: &Model) -> Vec<f64> {
    let mut z: Vec<f64> = model
        .levels()
        .filter(|(e, _)| {
            model
                .iter()
                .any(|r| matches!(&r.kind, ElementKind::Room(x) if x.level == e.id))
        })
        .map(|(_, l)| l.elevation)
        .collect();
    if z.is_empty() {
        z = model.levels().map(|(_, l)| l.elevation).collect();
    }
    z.sort_by(f64::total_cmp);
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    z
}

/// The upright foul drain pipes that are a fixture's drop, part of its
/// connecting pipe (pripájacie potrubie: its fall H, STN 73 6760 tab. 6),
/// no stack: upright pieces standing in one place that take in no other
/// pipe between their foot and their top, have no vent head or air
/// admittance valve, stay in their storey (down into its floor and the
/// ground under it, through no ceiling over a storey) and fall no more
/// than a connecting pipe may (tab. 6, its maximum; without the norm's
/// table 1,5 m, as the program takes a stack elsewhere). George
/// 2026-12-11: the D50 drop of a sink and of a washing machine through
/// the floor into the KG collector got stack marks and a stack's DN.
pub fn drops(model: &Model) -> Vec<ElementId> {
    let mut lying: Vec<(DVec3, DVec3)> = vec![];
    let mut upright: Vec<(ElementId, DVec2, f64, f64)> = vec![];
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        if p.kind() != SystemKind::Sanitary {
            continue;
        }
        let (a, b) = ends(model, p);
        if a.truncate().distance(b.truncate()) < 1e-6 {
            upright.push((e.id, a.truncate(), a.z.min(b.z), a.z.max(b.z)));
        } else {
            lying.push((a, b));
        }
    }
    let vents: Vec<DVec3> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(v) if v.kind == "hlavica" || v.kind == "privzdus" => {
                let p = v.host(model)?;
                let (a, b) = ends(model, p);
                Some(a.lerp(b, v.t))
            }
            _ => None,
        })
        .collect();
    let floors = storey_floors(model);
    let own = model
        .project_info()
        .map(|(_, p)| p.fire_params.as_slice())
        .unwrap_or(&[]);
    let most = fireparams::find(own, UNVENTED)
        .and_then(|t| num(t, "drop_m", "maximum"))
        .unwrap_or(1.5);
    // the storeys' ceilings: every storey's floor but the lowest's, and
    // the top storey's ceiling
    let top = model
        .levels()
        .filter(|(_, l)| floors.iter().any(|f| (f - l.elevation).abs() < 1e-6))
        .map(|(_, l)| l.elevation + l.height)
        .fold(f64::MIN, f64::max);
    let ceilings: Vec<f64> = floors.iter().skip(1).copied().chain([top]).collect();
    let mut out = vec![];
    let mut done: Vec<DVec2> = vec![];
    for u in &upright {
        if done.iter().any(|q| q.distance(u.1) < 0.05) {
            continue;
        }
        done.push(u.1);
        let here: Vec<&(ElementId, DVec2, f64, f64)> = upright
            .iter()
            .filter(|x| x.1.distance(u.1) < 0.05)
            .collect();
        let lo = here.iter().map(|x| x.2).fold(f64::MAX, f64::min);
        let hi = here.iter().map(|x| x.3).fold(f64::MIN, f64::max);
        let collects = lying.iter().any(|(a, b)| {
            [a, b]
                .iter()
                .any(|q| q.truncate().distance(u.1) < 0.05 && q.z > lo + 0.01 && q.z < hi - 0.01)
        });
        let vented = vents
            .iter()
            .any(|v| v.truncate().distance(u.1) < 0.05 && v.z > lo - 0.05);
        let through = ceilings
            .iter()
            .any(|f| lo < f - crate::drainnorm::CEILING_DIP && hi > f + 1e-6);
        if !collects && !vented && !through && hi - lo <= most + 1e-6 {
            out.extend(here.iter().map(|x| x.0));
        }
    }
    out
}

/// As far under a storey's floor as a pipe may dip and stay that
/// storey's (into the floor's own build-up), m: as the drawings' stack
/// marks take it.
pub const CEILING_DIP: f64 = 0.5;

/// The lying foul pipes in the ground: under the slab of the lowest
/// storey where one is over them, else under that storey's floor (out of
/// the building). Their least DN is the norm's for the ground (čl.
/// 6.5.1.3).
pub fn in_ground(model: &Model) -> Vec<ElementId> {
    let floors = storey_floors(model);
    let Some(&low) = floors.first() else {
        return vec![];
    };
    let low_levels: Vec<ElementId> = model
        .levels()
        .filter(|(_, l)| (l.elevation - low).abs() < 1e-6)
        .map(|(e, _)| e.id)
        .collect();
    let slabs: Vec<(&creabim_core::Slab, f64)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Slab(s) if low_levels.contains(&s.level) && s.boundary.len() > 2 => {
                let z = model.level(s.level).map_or(0.0, |l| l.elevation);
                Some((s, z + s.top_offset - s.thickness))
            }
            _ => None,
        })
        .collect();
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.kind() == SystemKind::Sanitary => {
                let (a, b) = ends(model, p);
                if a.truncate().distance(b.truncate()) < 1e-6 {
                    return None;
                }
                let top = a.z.max(b.z) + p.outer_mm / 2000.0;
                let mid = (a.truncate() + b.truncate()) / 2.0;
                let under = slabs
                    .iter()
                    .filter(|(s, _)| creabim_core::polygon::contains(&s.boundary, mid))
                    .map(|x| x.1)
                    .fold(None, |m: Option<f64>, z| Some(m.map_or(z, |m| m.min(z))))
                    .unwrap_or(low);
                (top < under + 1e-6).then_some(e.id)
            }
            _ => None,
        })
        .collect()
}

/// The foul pipes a condensate drains into first: those an HL21 drip
/// funnel or another condensate outlet (valve kind "kondenzat") sits on.
/// The condensate has no DU (STN EN 12056-2); STN 73 6760 čl. 9.4 gives
/// its pipe's least DN and fall.
pub fn condensate_pipes(model: &Model) -> Vec<ElementId> {
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(v) if v.kind == "kondenzat" => Some(v.pipe),
            _ => None,
        })
        .collect()
}

/// A heat pump's outdoor unit and its condensate (George 2026-12-11:
/// "na vonkajsej jednotke ... ci by to nemalo byt vyhrievane"): Midea's
/// installation manual of the M thermal split outdoor units (MHA-V4W to
/// V10W/D2N8, čl. 6.3) asks for an electric heating belt where the water
/// cannot drain away in frost, and a drainage channel round the
/// foundation (čl. 5.1).
#[derive(Clone, Debug, PartialEq)]
pub struct OutdoorCondensate {
    pub unit: ElementId,
    /// Midea's (the manual above), else another maker's.
    pub midea: bool,
    /// A pipe takes its condensate away; else it drips free.
    pub piped: bool,
}

/// The outdoor units of the model's heat pumps and how their condensate
/// goes.
pub fn outdoor_condensate(model: &Model) -> Vec<OutdoorCondensate> {
    use creabim_core::catalogue::heat;
    let ends: Vec<DVec3> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Pipe(p) if p.kind() == SystemKind::Sanitary => Some(ends(model, p)),
            _ => None,
        })
        .flat_map(|(a, b)| [a, b])
        .collect();
    model
        .iter()
        .filter_map(|e| {
            let ElementKind::Object(o) = &e.kind else {
                return None;
            };
            let key = creabim_core::objects::type_of(model, e)?
                .catalogue
                .as_deref()?;
            let (kind, _) = heat::of_key(key)?;
            if !heat::is_hp_outdoor(kind) {
                return None;
            }
            let floor = model.level(o.level).map_or(0.0, |l| l.elevation);
            let outlets: Vec<DVec3> = creabim_core::fixture::connectors(model, e)
                .into_iter()
                .filter(|c| c.kind == creabim_core::fixture::ConnKind::K)
                .map(|c| c.at + DVec3::Z * floor)
                .collect();
            if outlets.is_empty() {
                return None;
            }
            let piped = outlets
                .iter()
                .any(|c| ends.iter().any(|q| q.distance(*c) < 0.03));
            Some(OutdoorCondensate {
                unit: e.id,
                midea: kind == heat::HeatKind::HpOutdoorMidea,
                piped,
            })
        })
        .collect()
}

/// What the norm's checks found, for the drain calculation's window.
#[derive(Clone, Debug, PartialEq)]
pub enum NormCheck {
    /// Tab. 6: a connecting pipe longer, with more bends over 67° or a
    /// greater fall than recommended (`over` false) or allowed (true).
    Branch {
        pipe: ElementId,
        fixture: Option<ElementId>,
        what: BranchLimit,
        value: f64,
        limit: f64,
        over: bool,
    },
    /// Čl. 6.2.2.3: a connecting pipe from two fixtures or more straight
    /// into a collector has no cleanout.
    BranchCleanout { pipe: ElementId, fixtures: usize },
    /// Tab. 8: more WCs on a stack than its DN takes.
    Wcs {
        pipe: ElementId,
        wcs: usize,
        allowed: f64,
        dn: f64,
    },
    /// Čl. 6.4.2.1: the stack farthest from where the collector leaves
    /// the building is not vented over the roof.
    FarStackUnvented { pipe: ElementId, distance: f64 },
    /// Čl. 6.4.3.4: a vent's mouth nearer than allowed to a window or a
    /// door and not high enough over it.
    VentNearOpening {
        pipe: ElementId,
        opening: ElementId,
        distance: f64,
        over_top: f64,
    },
    /// Tab. 14: a collector this long with no cleanout.
    CleanoutSpacing {
        pipe: ElementId,
        length: f64,
        limit: f64,
    },
    /// Čl. 9.4: a condensate's pipe narrower or flatter than allowed.
    Condensate {
        pipe: ElementId,
        dn: f64,
        slope: f64,
        min_dn: f64,
        min_slope: f64,
    },
    /// Čl. 6.5.2.3: an elbow of a collector turning more than allowed.
    CollectorBend {
        pipe: ElementId,
        angle: f64,
        limit: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchLimit {
    Length,
    Bends,
    Drop,
}

impl NormCheck {
    pub fn pipe(&self) -> ElementId {
        match self {
            NormCheck::Branch { pipe, .. }
            | NormCheck::BranchCleanout { pipe, .. }
            | NormCheck::Wcs { pipe, .. }
            | NormCheck::FarStackUnvented { pipe, .. }
            | NormCheck::VentNearOpening { pipe, .. }
            | NormCheck::CleanoutSpacing { pipe, .. }
            | NormCheck::Condensate { pipe, .. }
            | NormCheck::CollectorBend { pipe, .. } => *pipe,
        }
    }
    /// It breaks the norm (red); else only over what it recommends.
    pub fn error(&self) -> bool {
        match self {
            NormCheck::Branch { over, .. } => *over,
            _ => true,
        }
    }
}

/// The cleanouts on the drain's pipes and the sewer manholes' (R.Š.,
/// Wavin Tegra) connections.
fn access(model: &Model) -> Access {
    let valves = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(v) if v.kind == "cistiaci" => {
                let p = v.host(model)?;
                let (a, b) = ends(model, p);
                Some((v.pipe, a.lerp(b, v.t)))
            }
            _ => None,
        })
        .collect();
    let holes = model
        .iter()
        .filter(|e| {
            creabim_core::objects::type_of(model, e)
                .and_then(|t| t.catalogue.as_deref())
                .and_then(creabim_core::catalogue::site::abbreviation)
                == Some("R.Š.")
        })
        .flat_map(|e| creabim_core::fixture::connectors(model, e))
        .filter(|c| c.kind == creabim_core::fixture::ConnKind::K)
        .map(|c| c.at.truncate())
        .collect();
    Access { valves, holes }
}

/// The norm's checks of a foul drainage's calculation `r` in `model`.
pub fn checks(model: &Model, r: &crate::sanitary::DrainResult, norm: &DrainNorm) -> Vec<NormCheck> {
    let mut out = vec![];
    let access = access(model);
    let cleanouts: Vec<ElementId> = access.valves.iter().map(|v| v.0).collect();
    // tab. 6 and čl. 6.2.2.3: the connecting pipes
    for b in &r.branches {
        let mut limit = |what, value: f64, lim: Option<(f64, f64)>| {
            let Some((rec, max)) = lim else {
                return;
            };
            let (over, limit) = if value > max + 0.005 {
                (true, max)
            } else if value > rec + 0.005 {
                (false, rec)
            } else {
                return;
            };
            out.push(NormCheck::Branch {
                pipe: b.last,
                fixture: b.fixture,
                what,
                value,
                limit,
                over,
            });
        };
        limit(BranchLimit::Length, b.length, norm.branch_length);
        limit(BranchLimit::Bends, b.bends as f64, norm.branch_bends);
        limit(BranchLimit::Drop, b.drop, norm.branch_drop);
        if norm.known()
            && b.into_collector
            && b.traps >= 2
            && !b.pipes.iter().any(|p| cleanouts.contains(p))
        {
            out.push(NormCheck::BranchCleanout {
                pipe: b.last,
                fixtures: b.traps,
            });
        }
    }
    // tab. 8: the WCs on each stack, at its foot
    if !norm.wc_per_stack.is_empty() {
        let mut seen: Vec<usize> = vec![];
        for p in r.pipes.iter().filter(|p| p.stack && !p.vent && p.wcs > 0) {
            let Some(s) = p.stack_of else {
                continue;
            };
            if seen.contains(&s) {
                continue;
            }
            let foot = r
                .pipes
                .iter()
                .filter(|q| q.stack_of == Some(s))
                .max_by_key(|q| q.wcs)
                .unwrap_or(p);
            seen.push(s);
            let dn = crate::sanitary::dn_of_inner(foot.proposed_inner_mm);
            if let Some(allowed) = norm.wcs_allowed(dn) {
                if foot.wcs as f64 > allowed + 1e-6 {
                    out.push(NormCheck::Wcs {
                        pipe: foot.id,
                        wcs: foot.wcs,
                        allowed,
                        dn,
                    });
                }
            }
        }
    }
    // čl. 9.4: the condensates' pipes
    if let (Some(min_dn), Some(min_slope)) = (norm.condensate_min_dn, norm.condensate_min_slope) {
        for p in r.pipes.iter().filter(|p| p.condensate) {
            let dn = crate::sanitary::dn_of_inner(p.proposed_inner_mm);
            let lying = !p.stack && !p.drop;
            if dn + 1e-6 < min_dn || lying && p.slope + 1e-6 < min_slope {
                out.push(NormCheck::Condensate {
                    pipe: p.id,
                    dn,
                    slope: p.slope,
                    min_dn,
                    min_slope,
                });
            }
        }
    }
    if norm.known() {
        out.extend(vent_checks(model, r, norm));
        out.extend(cleanout_checks(r, norm, &access));
        if let Some(limit) = norm.collector_max_bend {
            for (pipe, angle) in &r.collector_bends {
                // turned by two 45° elbows where it was set so
                let halved = matches!(model.get(*pipe).map(|e| &e.kind),
                    Some(ElementKind::Pipe(p)) if p.turn45 == Some(true));
                let angle = &if halved { angle / 2.0 } else { *angle };
                if *angle > limit + 0.5 {
                    out.push(NormCheck::CollectorBend {
                        pipe: *pipe,
                        angle: *angle,
                        limit,
                    });
                }
            }
        }
    }
    out
}

/// The tops of the stacks: by stack, its highest pipe and top, m.
fn stack_tops(model: &Model, r: &crate::sanitary::DrainResult) -> Vec<(usize, ElementId, DVec3)> {
    let mut out: Vec<(usize, ElementId, DVec3)> = vec![];
    for p in r.pipes.iter().filter(|p| p.stack) {
        let Some(s) = p.stack_of else {
            continue;
        };
        let Some(ElementKind::Pipe(pp)) = model.get(p.id).map(|e| &e.kind) else {
            continue;
        };
        let (a, b) = ends(model, pp);
        let top = if a.z > b.z { a } else { b };
        match out.iter_mut().find(|x| x.0 == s) {
            Some(x) if x.2.z < top.z => {
                x.1 = p.id;
                x.2 = top;
            }
            Some(_) => {}
            None => out.push((s, p.id, top)),
        }
    }
    out
}

/// Čl. 6.4.2.1 a) and 6.4.3.4.
fn vent_checks(
    model: &Model,
    r: &crate::sanitary::DrainResult,
    norm: &DrainNorm,
) -> Vec<NormCheck> {
    let mut out = vec![];
    let tops = stack_tops(model, r);
    let heads: Vec<DVec3> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Valve(v) if v.kind == "hlavica" => {
                let p = v.host(model)?;
                let (a, b) = ends(model, p);
                Some(a.lerp(b, v.t))
            }
            _ => None,
        })
        .collect();
    let over_roof = |top: DVec3| {
        creabim_core::roofmetal::over_roof(model, top)
            || heads
                .iter()
                .any(|h| h.truncate().distance(top.truncate()) < 0.05)
    };
    // the farthest stack along the pipes from the outlet
    if let Some(far) = r.stack_distance.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
        if let Some(t) = tops.iter().find(|t| t.0 == far.0) {
            if !over_roof(t.2) {
                out.push(NormCheck::FarStackUnvented {
                    pipe: t.1,
                    distance: far.1,
                });
            }
        }
    }
    // the vents' mouths and the windows and doors near them
    let (Some(away), Some(above)) = (norm.vent_from_openings, norm.vent_above_opening) else {
        return out;
    };
    for t in tops.iter().filter(|t| over_roof(t.2)) {
        for (id, a, b, top) in openings(model) {
            let d = segment_distance(t.2.truncate(), a, b);
            if d + 1e-6 < away && t.2.z < top + above - 1e-6 {
                out.push(NormCheck::VentNearOpening {
                    pipe: t.1,
                    opening: id,
                    distance: d,
                    over_top: t.2.z - top,
                });
            }
        }
    }
    out
}

/// The windows and doors: where they are in plan and their top, m.
fn openings(model: &Model) -> Vec<(ElementId, DVec2, DVec2, f64)> {
    use creabim_core::OpeningKind;
    model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Opening(o)
                if matches!(o.kind, OpeningKind::Door | OpeningKind::Window) =>
            {
                let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
                    return None;
                };
                let u = (w.end - w.start).try_normalize()?;
                let a = w.start + u * o.offset;
                let b = a + u * o.width;
                let z = model.level(w.level).map_or(0.0, |l| l.elevation);
                Some((e.id, a, b, z + w.base_offset + o.sill + o.height))
            }
            _ => None,
        })
        .collect()
}

fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let d = b - a;
    let l2 = d.length_squared();
    let t = if l2 < 1e-12 {
        0.0
    } else {
        ((p - a).dot(d) / l2).clamp(0.0, 1.0)
    };
    p.distance(a + d * t)
}

/// Tab. 14: the collectors as a graph of their pieces, cut at the
/// cleanouts: a cleanout on a collector, a manhole's connection, the foot
/// of a stack with a cleanout on it (čl. 6.3.1.2.2) and the outlet. From
/// each cleanout to the nearest other one, and from each free upper end
/// to the nearest one, along the pipes, no farther than tab. 14 allows
/// for the narrowest DN on the way.
fn cleanout_checks(
    r: &crate::sanitary::DrainResult,
    norm: &DrainNorm,
    access: &Access,
) -> Vec<NormCheck> {
    let mut out = vec![];
    if r.collector_pieces.is_empty() {
        return out;
    }
    let v3 = |p: [f64; 3]| DVec3::new(p[0], p[1], p[2]);
    // the points, merged within 3 cm, and the edges between them
    let mut pts: Vec<DVec3> = vec![];
    let at = |q: DVec3, pts: &mut Vec<DVec3>| -> usize {
        if let Some(i) = pts.iter().position(|p| p.distance(q) < 0.03) {
            return i;
        }
        pts.push(q);
        pts.len() - 1
    };
    // edges: from, to, length, DN, pipe
    let mut edges: Vec<(usize, usize, f64, f64, ElementId)> = vec![];
    let mut is_access: Vec<usize> = vec![];
    for c in &r.collector_pieces {
        let (a, b) = (v3(c.down), v3(c.up));
        let ia = at(a, &mut pts);
        let ib = at(b, &mut pts);
        // the cleanouts on it split it
        let mut cuts: Vec<f64> = access
            .valves
            .iter()
            .filter(|(p, _)| *p == c.pipe)
            .map(|(_, q)| {
                let d = b - a;
                ((*q - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)
            })
            .collect();
        cuts.sort_by(f64::total_cmp);
        let mut from = ia;
        let mut t0 = 0.0;
        for t in cuts {
            let q = a.lerp(b, t);
            let iq = at(q, &mut pts);
            is_access.push(iq);
            edges.push((from, iq, c.length * (t - t0), c.dn, c.pipe));
            from = iq;
            t0 = t;
        }
        edges.push((from, ib, c.length * (1.0 - t0), c.dn, c.pipe));
    }
    // the manholes' connections, the cleaned stacks' feet, the outlet
    for (i, p) in pts.iter().enumerate() {
        if access.holes.iter().any(|h| h.distance(p.truncate()) < 0.1)
            || r.outlet_at.is_some_and(|o| v3(o).distance(*p) < 0.03)
        {
            is_access.push(i);
        }
    }
    for (ids, foot) in &r.collector_feet {
        if ids
            .iter()
            .any(|id| access.valves.iter().any(|(p, _)| p == id))
        {
            let i = at(v3(*foot), &mut pts);
            is_access.push(i);
        }
    }
    is_access.sort_unstable();
    is_access.dedup();
    let n = pts.len();
    let mut adj: Vec<Vec<(usize, f64, f64, ElementId)>> = vec![vec![]; n];
    for &(a, b, l, dn, pipe) in &edges {
        adj[a].push((b, l, dn, pipe));
        adj[b].push((a, l, dn, pipe));
    }
    // from a point to every cleanout it reaches (not itself), each by
    // the shortest way: its distance and the narrowest DN on the way
    let reach = |s: usize| -> Vec<(f64, f64)> {
        let mut best = vec![f64::INFINITY; n];
        let mut dn = vec![f64::INFINITY; n];
        best[s] = 0.0;
        let mut todo = vec![s];
        while let Some(u) = todo.pop() {
            if u != s && is_access.contains(&u) {
                continue;
            }
            for &(v, l, d, _) in &adj[u] {
                if best[u] + l + 1e-9 < best[v] {
                    best[v] = best[u] + l;
                    dn[v] = dn[u].min(d);
                    todo.push(v);
                }
            }
        }
        is_access
            .iter()
            .filter(|&&v| v != s && best[v].is_finite())
            .map(|&v| (best[v], dn[v]))
            .collect()
    };
    let free_ends: Vec<usize> = (0..n)
        .filter(|&i| adj[i].len() == 1 && !is_access.contains(&i))
        .collect();
    for s in is_access.iter().copied().chain(free_ends) {
        if adj[s].is_empty() {
            continue;
        }
        // it is cleaned from any cleanout within tab. 14 of the way there
        // (George 2026-12-12: his K1 run in D125 + D160 reaches the R.Š.
        // 17 m off, under the 18 m of DN 125, but the nearer foot of K2
        // only through D110, 12 m), else told by the nearest
        let ways: Vec<(f64, f64)> = reach(s)
            .into_iter()
            .filter_map(|(d, dn)| Some((d, norm.cleanout_spacing(dn)?)))
            .collect();
        if ways.iter().any(|&(d, limit)| d <= limit + 0.05) {
            continue;
        }
        let Some(&(d, limit)) = ways.iter().min_by(|a, b| a.0.total_cmp(&b.0)) else {
            continue;
        };
        // told on the pipe at the point
        let pipe = adj[s][0].3;
        if !out.iter().any(|c| {
            matches!(c, NormCheck::CleanoutSpacing { pipe: p, length, .. }
                if *p == pipe && (length - d).abs() < 0.05)
        }) {
            out.push(NormCheck::CleanoutSpacing {
                pipe,
                length: d,
                limit,
            });
        }
    }
    out
}

/// Where the collectors can be cleaned: the cleanouts (on which pipe, at
/// which point, m) and the manholes' connections in plan.
struct Access {
    valves: Vec<(ElementId, DVec3)>,
    holes: Vec<DVec2>,
}

/// Tab. 5: the row of fixture `e` itself, by its family and name (the
/// table's other rows count fixtures on the pipe, see
/// [`DrainNorm::branch_min_for`]); whether it is a urinal. WCs keep the
/// calculation's own least DN (Nastavenia, 100 by default): the flush
/// volume the table asks for is not known of a WC (a pressure flusher's
/// row is taken by the calculation, which knows it).
pub fn branch_key(model: &Model, e: &Element) -> (Option<&'static str>, bool) {
    let family = creabim_core::fixture::family_of(model, e).unwrap_or_default();
    let text = crate::fixtures::normalize(&format!("{family} {}", e.name));
    let has = |w: &[&str]| w.iter().any(|w| text.contains(w));
    if has(&["pisoar", "urinal"]) {
        let wall = has(&["stani", "stena", "stien", "zlab", "stall", "wall", "trough"]);
        return (
            Some(if wall {
                "urinal_stall_or_wall"
            } else {
                "urinal"
            }),
            true,
        );
    }
    if has(&["zlab", "fontan", "fountain", "trough"]) {
        return (Some("wash_trough_or_fountain"), false);
    }
    if crate::fixturespec::is_sink(family) {
        let long = creabim_core::objects::type_of(model, e).is_some_and(|t| {
            let z = t.size();
            z.x.max(z.y) > 1.5 + 1e-6
        });
        if long {
            return (Some("large_kitchen_sink_over_1_5m"), false);
        }
    }
    (None, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tables() -> Vec<ParamTable> {
        // made-up values of the tables' shape, not the norm's
        fireparams::parse(
            "#table drain_collector_capacity\n#norm X\n#edition t\n#columns slope_pct\tq100\tv100\tq125\tv125\n1,0\t4\t0,8\t6\t0,9\n2,0\t6\t1,0\t9\t1,2\n\
             #table drain_collector_rules\n#norm X\n#edition t\n#columns key\tvalue\ncollector_fill\t0,7\ncollector_min_dn_ground\t100\n\
             #table drain_cleanout_spacing\n#norm X\n#edition t\n#columns key\tdn_max\tm\nany\t100\t10\nfoul_100_300\t300\t15\n\
             #table drain_wc_per_stack\n#norm X\n#edition t\n#columns dn\tmain_vent\tsecondary_vent\n90\t5\t9\n100\t10\t20\n\
             #table drain_min_dn_unvented_branch\n#norm X\n#edition t\n#columns key\tdn\nmore_than_one_fixture\t50\nurinal\t50\ntwo_or_more_urinals\t60\nmore_than_6_urinals\t100\n",
        )
    }

    #[test]
    fn the_tables_are_read_and_interpolated() {
        let n = DrainNorm::from_tables(&tables());
        assert!(n.known());
        assert_eq!(n.collector_fill, Some(0.7));
        assert_eq!(n.collector_min_dn_ground, Some(100.0));
        assert_eq!(n.collector_capacity(100.0, 0.01), Some((4.0, 0.8)));
        let (q, v) = n.collector_capacity(100.0, 0.015).unwrap();
        assert!((q - 5.0).abs() < 1e-9 && (v - 0.9).abs() < 1e-9);
        // steeper than the table: as its steepest; flatter: none
        assert_eq!(n.collector_capacity(125.0, 0.05), Some((9.0, 1.2)));
        assert_eq!(n.collector_capacity(100.0, 0.005), None);
        // a DN the table has no column of
        assert_eq!(n.collector_capacity(70.0, 0.02), None);
        assert_eq!(n.cleanout_spacing(100.0), Some(10.0));
        assert_eq!(n.cleanout_spacing(125.0), Some(15.0));
        assert_eq!(n.wcs_allowed(100.0), Some(10.0));
        assert_eq!(n.wcs_allowed(70.0), None);
        assert!(!DrainNorm::default().known());
        // tab. 5 (made-up values): by how many fixtures and urinals
        assert_eq!(n.branch_dn("urinal"), Some(50.0));
        assert_eq!(n.branch_min_for(1, 0), 0.0);
        assert_eq!(n.branch_min_for(2, 0), 50.0);
        assert_eq!(n.branch_min_for(3, 2), 60.0);
        assert_eq!(n.branch_min_for(7, 7), 100.0);
    }

    #[test]
    fn a_collector_end_is_cleaned_from_any_cleanout_within_its_ways_limit() {
        // made-up spacing: up to DN 100 10 m, DN 125-300 15 m
        let norm = DrainNorm::from_tables(&tables());
        let piece = |a: [f64; 3], b: [f64; 3], dn: f64| crate::sanitary::CollectorPiece {
            pipe: ElementId::new(),
            down: a,
            up: b,
            length: DVec3::from(a).distance(DVec3::from(b)),
            dn,
        };
        // a free end 9 m up a DN 125 to a junction; 4 m on through a
        // DN 100 to a manhole's connection, the other way a DN 125 to the
        // outlet
        let run = |west: f64| crate::sanitary::DrainResult {
            collector_pieces: vec![
                piece([0.0, 0.0, 0.0], [0.0, 9.0, 0.0], 125.0),
                piece([0.0, 0.0, 0.0], [4.0, 0.0, 0.0], 100.0),
                piece([-west, 0.0, 0.0], [0.0, 0.0, 0.0], 125.0),
            ],
            outlet_at: Some([-west, 0.0, 0.0]),
            ..Default::default()
        };
        let access = Access {
            valves: vec![],
            holes: vec![DVec2::new(4.0, 0.0)],
        };
        // 13 m to the manhole through DN 100 (over 10), 14 m to the
        // outlet through DN 125 (under 15): cleaned from the outlet
        assert!(cleanout_checks(&run(5.0), &norm, &access).is_empty());
        // 16 m to the outlet too: the end told by the nearest (and the
        // manhole 11 m from the outlet through the DN 100)
        let c = cleanout_checks(&run(7.0), &norm, &access);
        assert!(
            c.iter().any(
                |c| matches!(c, NormCheck::CleanoutSpacing { length, limit, .. }
                if (length - 13.0).abs() < 1e-6 && *limit == 10.0)
            ),
            "{c:?}"
        );
    }
}
