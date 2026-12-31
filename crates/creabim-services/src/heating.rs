//! A two-pipe heating system, as PilonDesigner's `HeatingAnalyzer` with
//! its HERZ presetting (`herzpreset.ts`): each radiator's flow from its
//! output at the design temperatures (STN EN 442), the supply and the
//! return sized for at most 0.8 m/s along the mains, 0.5 m/s to one
//! radiator and 150 Pa/m; every radiator's circuit is the supply to it,
//! its own radiator and valve (10 kPa) and the return from it. The worst
//! circuit sets the pump; the others are throttled by presetting their
//! valves, upstream ones first, with kv = Q / √(Δp / 100) as HERZ's
//! programs for STRÖMAX MS, TS-98-V and the differential pressure
//! regulators.

use crate::fluid::Fluid;
use crate::herzvalves::{self, HerzValve};
use crate::hydraulics;
use crate::tree::{self, Tree};
use creabim_core::catalogue::radiators::Heater;
use creabim_core::fixture::ConnKind;
use creabim_core::mep::Valve;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec3;

/// The design of a heating system.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct HeatSettings {
    pub supply_c: f64,
    pub return_c: f64,
    pub room_c: f64,
    /// The greatest velocity along the mains and to one radiator, m/s.
    pub vmax_main: f64,
    pub vmax_branch: f64,
    /// The greatest loss per metre, Pa/m.
    pub rmax: f64,
    pub min_inner_mm: f64,
    /// A radiator and its valve, kPa.
    pub terminal_kpa: f64,
    /// The heat source, kPa.
    pub source_kpa: f64,
    /// The pump's reserve, %.
    pub reserve_pct: f64,
    /// Local losses (fittings) as a share of friction.
    pub local_share: f64,
}

impl Default for HeatSettings {
    fn default() -> Self {
        HeatSettings {
            supply_c: 55.0,
            return_c: 45.0,
            room_c: 20.0,
            vmax_main: 0.8,
            vmax_branch: 0.5,
            rmax: 150.0,
            min_inner_mm: 10.0,
            terminal_kpa: 10.0,
            source_kpa: 15.0,
            reserve_pct: 10.0,
            local_share: 0.3,
        }
    }
}

impl HeatSettings {
    pub fn dt(&self) -> f64 {
        (self.supply_c - self.return_c).max(0.1)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RadiatorResult {
    pub id: ElementId,
    pub name: String,
    pub power_w: f64,
    pub flow_ls: f64,
    /// Losses along the supply to it and the return from it, Pa.
    pub supply_pa: f64,
    pub return_pa: f64,
    /// Its whole circuit, with its radiator and valve and the valves'
    /// presettings, Pa.
    pub circuit_pa: f64,
    /// What is still left to throttle, Pa.
    pub throttle_pa: f64,
    pub critical: bool,
    /// On the return too.
    pub returned: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PipeResult {
    pub id: ElementId,
    pub code: String,
    pub flow_ls: f64,
    pub radiators: usize,
    pub size: String,
    pub proposed: String,
    pub proposed_mm: f64,
    pub velocity_ms: f64,
    pub r_pa_m: f64,
    pub loss_pa: f64,
    pub critical: bool,
    pub too_fast: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresetNote {
    #[default]
    None,
    /// Even the smallest presetting throttles too little.
    Under,
    /// Wide open: its circuit is the critical one.
    Open,
}

/// A valve's presetting.
#[derive(Clone, Debug, PartialEq)]
pub struct PresetRow {
    pub valve: ElementId,
    pub product: &'static str,
    pub dn: u32,
    pub code: &'static str,
    pub flow_m3h: f64,
    /// The loss it should take, kPa.
    pub target_kpa: f64,
    pub kv_req: f64,
    pub preset: &'static str,
    pub kv: f64,
    pub dp_kpa: f64,
    pub note: PresetNote,
}

/// A balancing valve to put in: HERZ's default for the pipe (STRÖMAX MS
/// up to DN 20, STRÖMAX 4217 GM above), preset as HERZ's program does.
#[derive(Clone, Debug, PartialEq)]
pub struct ProposedValve {
    /// The pipe, the place along it, the water against its direction.
    pub pipe: ElementId,
    pub t: f64,
    pub flow_back: bool,
    pub product: &'static HerzValve,
    pub dn: u32,
    pub code: &'static str,
    pub flow_m3h: f64,
    /// The loss it should take, kPa, and what it takes at its presetting.
    pub target_kpa: f64,
    pub preset: &'static str,
    pub kv: f64,
    pub dp_kpa: f64,
    /// The radiators and manifolds behind it.
    pub terminals: Vec<ElementId>,
}

/// Where the terminals that need a balancing valve get it: from each
/// one's stretch, up the tree while the stretch above serves only
/// terminals that need one too; each stretch once.
fn balance_points(
    parent: &[Option<usize>],
    below: &[Vec<usize>],
    starts: &[usize],
    need: &[bool],
) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    for &i in starts {
        let mut at = i;
        while let Some(p) = parent[at] {
            if below[p].iter().all(|&h| need[h]) {
                at = p;
            } else {
                break;
            }
        }
        if !out.contains(&at) {
            out.push(at);
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourcePump {
    pub unit: String,
    pub curve: &'static str,
    pub esp_kpa: Option<f64>,
    pub need_kpa: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeatResult {
    pub radiators: Vec<RadiatorResult>,
    pub pipes: Vec<PipeResult>,
    pub presets: Vec<PresetRow>,
    /// Balancing valves the system needs and has not: where a manifold
    /// with no presettable valve on its way is left with pressure to
    /// throttle (a radiator is throttled by its own valve's presetting).
    pub proposed: Vec<ProposedValve>,
    pub flow_ls: f64,
    pub power_w: f64,
    /// The critical circuit, Pa.
    pub critical_pa: f64,
    /// The pump: its head, kPa and m.
    pub pump_kpa: f64,
    pub pump_m: f64,
    /// Radiators of no known output.
    pub no_power: usize,
    pub no_return: bool,
    pub unreached: usize,
    /// The underfloor heating's manifolds on the system, their output,
    /// flow and index circuit taken from its design (George 2026-11-30),
    /// and the water it is designed for: supply and return, °C.
    pub manifolds: Vec<ManifoldOnSystem>,
    /// The heat source's own pump: the unit, the hydrobox whose curve it
    /// is read on, the available external pressure at the flow, kPa
    /// (none past the curve's flows), and what the system asks of it,
    /// kPa: the critical circuit with the reserve.
    pub source_pump: Option<SourcePump>,
    /// A pump of the catalogue for the flow and head, put in when the
    /// source has none or its own is too weak (George 2026-12-04).
    pub pump: Option<&'static crate::circpump::CircPump>,
    /// The water the system runs at when it feeds only underfloor
    /// heating manifolds: theirs, supply and return, °C (George
    /// 2026-11-30: the window shows these, not its own).
    pub ufh_water: Option<(f64, f64)>,
}

/// An underfloor heating manifold fed by the system.
#[derive(Clone, Debug, PartialEq)]
pub struct ManifoldOnSystem {
    pub id: ElementId,
    pub supply_c: f64,
    pub return_c: f64,
    /// Its output, W, and flow, l/s, the loops' and its radiators'.
    pub power_w: f64,
    pub flow_ls: f64,
    /// Its index circuit with the valve wide open, kPa: what it takes in
    /// place of a radiator and its valve.
    pub dp_kpa: f64,
}

/// The manifolds of the underfloor heating's design among `ids`.
fn manifolds_of(model: &Model, ids: &[ElementId]) -> Vec<ManifoldOnSystem> {
    let is_manifold = |id: &ElementId| {
        model
            .get(*id)
            .and_then(|e| creabim_core::fixture::family_of(model, e))
            .is_some_and(creabim_core::fixture::is_manifold)
    };
    if !ids.iter().any(is_manifold) {
        return vec![];
    }
    let fs: crate::floorheat::Settings =
        creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
    let d = crate::floorheat::design(model, &crate::floorheat::heat_opts(model), &fs);
    let (sup, ret) = (fs.supply_c, fs.supply_c - fs.sigma_k);
    let w = Fluid::water((sup + ret) / 2.0);
    d.manifolds
        .iter()
        .filter_map(|m| {
            let id = m.element.filter(|id| ids.contains(id))?;
            Some(ManifoldOnSystem {
                id,
                supply_c: sup,
                return_c: ret,
                power_w: m.flow_ls / 1000.0 * w.rho * w.cp * fs.sigma_k,
                flow_ls: m.flow_ls,
                dp_kpa: m.dp_kpa,
            })
        })
        .collect()
}

/// A valve on the system's pipes, and its HERZ product.
struct OnPipe {
    id: ElementId,
    stretch: usize,
    product: Option<(&'static HerzValve, &'static herzvalves::HerzSize)>,
    preset: Option<String>,
    /// Its local loss coefficient where it has no HERZ product: its
    /// kind's, or for an air vent or a drain cock on a tee the maker's ζ
    /// of the tee straight through (none on other pipes: the share of
    /// local losses takes it).
    zeta: Option<f64>,
}

/// One tree, sized.
struct Side {
    tree: Tree,
    q: Vec<f64>,
    below: Vec<Vec<usize>>,
    sizes: Vec<Vec<(f64, f64, String)>>,
    pick: Vec<Option<usize>>,
    loss: Vec<(f64, f64, f64)>,
    valves: Vec<OnPipe>,
    /// The water's density, kg/m³.
    rho: f64,
}

/// The heating system of the model (supply `UKP`, return `UKS`).
pub fn run(model: &Model, s: &HeatSettings) -> Option<HeatResult> {
    let sup = tree::build_objects(model, "UKP", ConnKind::UKP, true)?;
    let ret = tree::build_objects(model, "UKS", ConnKind::UKS, true);
    Some(calc(model, sup, ret, s))
}

/// A radiator's output at the design temperatures, W: none when it is
/// not a panel of the catalogue.
pub fn radiator_w(model: &Model, id: ElementId, s: &HeatSettings) -> Option<f64> {
    let e = model.get(id)?;
    let t = creabim_core::objects::type_of(model, e)?;
    let p = Heater::of_key(t.catalogue.as_deref()?)?;
    Some(p.output_w(crate::radiators::delta_t(s.supply_c, s.return_c, s.room_c)))
}

fn valves_on(model: &Model, t: &Tree, medium: &str) -> Vec<OnPipe> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Valve(v) = &e.kind else {
            continue;
        };
        if v.kind_def().is_none_or(|k| k.terminal || k.nocalc) {
            continue;
        }
        let Some(ElementKind::Pipe(p)) = model.get(v.pipe).map(|e| &e.kind) else {
            continue;
        };
        let z = DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
        let at = (p.start + z).lerp(p.end + z, v.t);
        let Some(i) = t.stretches.iter().position(|st| {
            st.id == v.pipe && {
                let d = st.b - st.a;
                let k = (at - st.a).dot(d) / d.length_squared().max(1e-12);
                (-1e-6..=1.0 + 1e-6).contains(&k)
            }
        }) else {
            continue;
        };
        let product = product_of(v, p, medium);
        let zeta = match v.kind.as_str() {
            "odvzdusnenie" | "vypustenie" => crate::makerzeta::zeta(
                &p.pipe_type,
                crate::makerzeta::Part::TeeThrough,
                p.nominal_mm,
                false,
            ),
            _ if product.is_none() => v.kind_def().and_then(|k| k.zeta),
            _ => None,
        };
        out.push(OnPipe {
            id: e.id,
            stretch: i,
            product,
            preset: v.preset.clone(),
            zeta,
        });
    }
    out
}

/// A valve's HERZ product and size: chosen, or HERZ's default on HERZ
/// pipes.
fn product_of(
    v: &Valve,
    p: &creabim_core::mep::Pipe,
    medium: &str,
) -> Option<(&'static HerzValve, &'static herzvalves::HerzSize)> {
    let ty = crate::pipe_types::by_id(&p.pipe_type);
    let dn = herzvalves::dn_for(p.outer_mm, p.inner_mm);
    let h = match v.product.as_deref() {
        Some("") => return None,
        Some(id) => herzvalves::by_id(id)?,
        None => {
            let herz = ty
                .and_then(|t| t.manufacturer.as_deref())
                .is_some_and(|m| m.starts_with("HERZ"));
            if !herz {
                return None;
            }
            herzvalves::default_for(&v.kind, medium, dn)?
        }
    };
    Some((h, h.size_for(dn)))
}

/// A valve's kv: at its presetting, else its widest presetting, else kvs.
fn kv_of(v: &OnPipe, open: bool) -> Option<f64> {
    let (h, s) = v.product?;
    let pre = h.presets_of(s);
    if !open {
        if let Some(k) = v
            .preset
            .as_deref()
            .and_then(|p| pre.iter().find(|x| x.0 == p))
        {
            return Some(k.1);
        }
    }
    pre.iter()
        .map(|x| x.1)
        .reduce(f64::max)
        .or((s.kvs > 0.0).then_some(s.kvs))
}

fn side(
    model: &Model,
    tree: Tree,
    flow_of: &dyn Fn(ElementId) -> f64,
    main: &dyn Fn(ElementId) -> bool,
    fluid: &Fluid,
    s: &HeatSettings,
) -> Side {
    let below = tree.terminals_below();
    let n = tree.stretches.len();
    let q: Vec<f64> = below
        .iter()
        .map(|b| b.iter().map(|&h| flow_of(tree.terminals[h].id)).sum())
        .collect();
    let types: Vec<_> = tree
        .stretches
        .iter()
        .map(|st| crate::pipe_types::by_id(&st.pipe.pipe_type))
        .collect();
    let sizes: Vec<Vec<(f64, f64, String)>> = types
        .iter()
        .map(|ty| {
            ty.map_or_else(Vec::new, |ty| {
                ty.sizes
                    .iter()
                    .filter(|z| z.inner_mm >= s.min_inner_mm)
                    .map(|z| (z.nominal_mm, z.inner_mm, ty.size_label(z.nominal_mm, None)))
                    .collect()
            })
        })
        .collect();
    let kb: Vec<f64> = types
        .iter()
        .map(|t| t.map_or(0.007, |t| t.roughness_mm) / 1000.0)
        .collect();
    let mut pick: Vec<Option<usize>> = (0..n)
        .map(|i| {
            // a manifold is fed by a main, not a radiator's branch
            let to_main = below[i].iter().any(|&h| main(tree.terminals[h].id));
            let vmax = if below[i].len() <= 1 && !to_main {
                s.vmax_branch
            } else {
                s.vmax_main
            };
            let z = &sizes[i];
            z.iter()
                .position(|z| {
                    hydraulics::velocity(q[i], z.1 / 1000.0) <= vmax
                        && hydraulics::r(q[i], z.1 / 1000.0, kb[i], fluid) <= s.rmax
                })
                .or(z.len().checked_sub(1))
        })
        .collect();
    let inner = |i: usize, pick: &[Option<usize>]| {
        pick[i].map_or(tree.stretches[i].pipe.inner_mm, |k| sizes[i][k].1)
    };
    for _ in 0..4 {
        for i in (0..n).rev() {
            let Some(p) = tree.stretches[i].parent else {
                continue;
            };
            let need = inner(i, &pick);
            if inner(p, &pick) + 1e-6 < need {
                if let Some(k) = sizes[p].iter().position(|z| z.1 + 1e-6 >= need) {
                    pick[p] = Some(k);
                }
            }
        }
        for (_, parts) in tree.by_pipe() {
            if let Some(big) = parts
                .iter()
                .copied()
                .max_by(|&a, &b| inner(a, &pick).total_cmp(&inner(b, &pick)))
            {
                for &p in &parts {
                    pick[p] = pick[big];
                }
            }
        }
    }
    // the maker's ζ of its fittings where it gives them, else the share
    let joints = crate::makerzeta::joints(&tree);
    let nominal = |i: usize| pick[i].map_or(tree.stretches[i].pipe.nominal_mm, |k| sizes[i][k].0);
    let loss = (0..n)
        .map(|i| {
            let d = inner(i, &pick) / 1000.0;
            let r = hydraulics::r(q[i], d, kb[i], fluid);
            let v = hydraulics::velocity(q[i], d);
            let st = &tree.stretches[i];
            let local = crate::makerzeta::stretch_zeta(
                &st.pipe.pipe_type,
                joints[i],
                nominal(i),
                st.parent.map(nominal),
            );
            let z = match local {
                Some(z) => r * st.length() + z * fluid.rho * v * v / 2.0,
                None => r * st.length() * (1.0 + s.local_share),
            };
            (r, v, z)
        })
        .collect();
    let medium = "ukur";
    let valves = valves_on(model, &tree, medium);
    Side {
        tree,
        q,
        below,
        sizes,
        pick,
        loss,
        valves,
        rho: fluid.rho,
    }
}

impl Side {
    /// The stretches from a terminal back to the root.
    fn way(&self, h: usize) -> Vec<usize> {
        let mut v = vec![];
        let mut at = self
            .tree
            .stretches
            .iter()
            .position(|st| st.terminals.contains(&h));
        while let Some(i) = at {
            v.push(i);
            at = self.tree.stretches[i].parent;
        }
        v
    }
    /// The loss along a terminal's way, Pa: friction and the valves (wide
    /// open, or at their presettings).
    fn path_pa(&self, h: usize, open: bool) -> f64 {
        let way = self.way(h);
        let mut p: f64 = way.iter().map(|&i| self.loss[i].2).sum();
        for v in &self.valves {
            if way.contains(&v.stretch) {
                if let Some(kv) = kv_of(v, open) {
                    p += herzvalves::dp_kpa(self.q[v.stretch] * 3.6, kv) * 1000.0;
                } else if let Some(z) = v.zeta {
                    let w = self.loss[v.stretch].1;
                    p += z * self.rho * w * w / 2.0;
                }
            }
        }
        p
    }
    fn terminal_of(&self, id: ElementId) -> Option<usize> {
        self.tree.terminals.iter().position(|t| t.id == id)
    }
}

/// The pump in the model's heat source, where its maker draws one: a
/// Midea indoor unit, on its hydrobox's curve (George 2026-11-30).
fn source_pump(model: &Model, flow_ls: f64, need_kpa: f64) -> Option<SourcePump> {
    use creabim_core::catalogue::{heat, midea};
    model.iter().find_map(|e| {
        if !matches!(e.kind, creabim_core::ElementKind::Object(_)) {
            return None;
        }
        let key = creabim_core::objects::type_of(model, e)?
            .catalogue
            .as_deref()?;
        let (kind, size) = heat::of_key(key)?;
        let (curve, pts) = midea::esp_curve(kind, size)?;
        Some(SourcePump {
            unit: e.name.clone(),
            curve,
            esp_kpa: midea::esp_at(pts, flow_ls * 3.6),
            need_kpa,
        })
    })
}

/// The balancing valves to put in: for each manifold with no presettable
/// valve on its way, what is left to throttle (`left`, Pa) is taken by a
/// balancing valve on its branch, on the return where there is one: as
/// high up as the branch serves only such manifolds.
fn propose(
    model: &Model,
    rads: &[(ElementId, String, f64)],
    manifolds: &[ManifoldOnSystem],
    sides: &[&Side],
    left: &[f64],
) -> Vec<ProposedValve> {
    let presettable = |sd: &Side, h: usize| {
        let way = sd.way(h);
        sd.valves.iter().any(|v| {
            way.contains(&v.stretch) && v.product.is_some_and(|(h, z)| !h.presets_of(z).is_empty())
        })
    };
    let Some(sd) = sides.last().copied() else {
        return vec![];
    };
    let to_root = sides.len() > 1;
    let n = sd.tree.terminals.len();
    // what each terminal of the side still has to throttle, Pa
    let mut need_pa = vec![0.0; n];
    for (k, r) in rads.iter().enumerate() {
        let Some(h) = sd.terminal_of(r.0) else {
            continue;
        };
        let manifold = manifolds.iter().any(|m| m.id == r.0);
        let unvalved = manifold
            && !sides
                .iter()
                .any(|s| s.terminal_of(r.0).is_some_and(|h| presettable(s, h)));
        if unvalved && left[k] > 1.0 {
            need_pa[h] = left[k];
        }
    }
    let need: Vec<bool> = need_pa.iter().map(|&p| p > 0.0).collect();
    let starts: Vec<usize> = (0..n)
        .filter(|&h| need[h])
        .filter_map(|h| {
            sd.tree
                .stretches
                .iter()
                .position(|st| st.terminals.contains(&h))
        })
        .collect();
    let parent: Vec<Option<usize>> = sd.tree.stretches.iter().map(|st| st.parent).collect();
    let mut out = vec![];
    for i in balance_points(&parent, &sd.below, &starts, &need) {
        // a balancing valve already there is preset by the calculation
        if sd
            .valves
            .iter()
            .any(|v| v.stretch == i && v.product.is_some_and(|(h, _)| h.kind == "vyvazovaci"))
        {
            continue;
        }
        let st = &sd.tree.stretches[i];
        let dn = herzvalves::dn_for(st.pipe.outer_mm, st.pipe.inner_mm);
        let Some(h) = herzvalves::default_for("vyvazovaci", "ukur", dn) else {
            continue;
        };
        let z = h.size_for(dn);
        let pre = h.presets_of(z);
        let q = sd.q[i] * 3.6;
        if q <= 0.0 {
            continue;
        }
        // the least any terminal behind it has left, so none is
        // throttled more than it should be
        let behind: Vec<usize> = sd.below[i].clone();
        let excess = behind
            .iter()
            .map(|&h| need_pa[h])
            .fold(f64::INFINITY, f64::min)
            / 1000.0;
        let kv_max = pre.iter().map(|x| x.1).fold(0.0, f64::max);
        let base = herzvalves::dp_kpa(q, kv_max);
        let Some(p) = herzvalves::pick(pre, q, base + excess) else {
            continue;
        };
        if p.open {
            continue;
        }
        // 0,3 m in from where the branch leaves the main
        let len = st.length();
        let dir = (st.b - st.a).normalize_or_zero();
        let at = st.a + dir * 0.3_f64.min(len * 0.5);
        let pp = &st.pipe;
        let zl = DVec3::Z * model.level(pp.level).map_or(0.0, |l| l.elevation);
        let (a, b) = (pp.start + zl, pp.end + zl);
        let ab = b - a;
        let t = ((at - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let flow = if to_root { st.a - st.b } else { st.b - st.a };
        out.push(ProposedValve {
            pipe: st.id,
            t,
            flow_back: flow.dot(ab) < 0.0,
            product: h,
            dn: z.dn,
            code: z.code,
            flow_m3h: q,
            target_kpa: base + excess,
            preset: p.preset,
            kv: p.kv,
            dp_kpa: p.dp_kpa,
            terminals: behind.iter().map(|&h| sd.tree.terminals[h].id).collect(),
        });
    }
    out
}

fn calc(model: &Model, sup: Tree, ret: Option<Tree>, s: &HeatSettings) -> HeatResult {
    // a system feeding only underfloor heating manifolds runs at their
    // water (the heat pump to the manifold)
    let ids: Vec<ElementId> = sup.terminals.iter().map(|t| t.id).collect();
    let manifolds = manifolds_of(model, &ids);
    let mut s = *s;
    let ufh_water = (!manifolds.is_empty() && manifolds.len() == ids.len())
        .then(|| (manifolds[0].supply_c, manifolds[0].return_c));
    if let Some((a, b)) = ufh_water {
        s.supply_c = a;
        s.return_c = b;
    }
    let s = &s;
    let mean = Fluid::water((s.supply_c + s.return_c) / 2.0);
    let dt = s.dt();
    let mut out = HeatResult {
        no_return: ret.is_none(),
        ufh_water,
        unreached: sup.unreached.len() + ret.as_ref().map_or(0, |r| r.unreached.len()),
        ..HeatResult::default()
    };
    // the radiators, by the supply
    let rads: Vec<(ElementId, String, f64)> = sup
        .terminals
        .iter()
        .map(|t| {
            let w = match manifolds.iter().find(|m| m.id == t.id) {
                Some(m) => m.power_w,
                None => radiator_w(model, t.id, s).unwrap_or(0.0),
            };
            (t.id, t.name.clone(), w)
        })
        .collect();
    out.no_power = rads.iter().filter(|r| r.2 <= 0.0).count();
    let flow_of = |id: ElementId| match manifolds.iter().find(|m| m.id == id) {
        Some(m) => m.flow_ls,
        None => rads
            .iter()
            .find(|r| r.0 == id)
            .map_or(0.0, |r| mean.flow_for_power(r.2, dt)),
    };
    // a manifold takes its index circuit, a radiator its valve
    let term_of = |id: ElementId| {
        manifolds
            .iter()
            .find(|m| m.id == id)
            .map_or(s.terminal_kpa, |m| m.dp_kpa)
            * 1000.0
    };
    let main = |id: ElementId| manifolds.iter().any(|m| m.id == id);
    let sup = side(model, sup, &flow_of, &main, &Fluid::water(s.supply_c), s);
    let ret = ret.map(|t| side(model, t, &flow_of, &main, &Fluid::water(s.return_c), s));
    let sides: Vec<&Side> = std::iter::once(&sup).chain(ret.as_ref()).collect();
    // each circuit with the valves wide open
    let circuit = |k: usize, open: bool| -> (f64, f64, bool) {
        let id = rads[k].0;
        let a = sup.terminal_of(id).map_or(0.0, |h| sup.path_pa(h, open));
        let rt = ret.as_ref().and_then(|r| r.terminal_of(id).map(|h| (r, h)));
        let b = rt.map_or(0.0, |(r, h)| r.path_pa(h, open));
        (a, b, rt.is_some())
    };
    let open: Vec<f64> = (0..rads.len())
        .map(|k| {
            let (a, b, _) = circuit(k, true);
            a + b + term_of(rads[k].0)
        })
        .collect();
    let m = open.iter().copied().fold(0.0, f64::max);
    // presettings, upstream valves first
    let mut applied = vec![0.0; rads.len()];
    let mut order: Vec<(usize, usize)> = vec![];
    for (si, sd) in sides.iter().enumerate() {
        for (vi, v) in sd.valves.iter().enumerate() {
            if v.product.is_some_and(|(h, z)| !h.presets_of(z).is_empty()) && sd.q[v.stretch] > 0.0
            {
                order.push((si, vi));
            }
        }
    }
    order.sort_by_key(|&(si, vi)| {
        std::cmp::Reverse(sides[si].below[sides[si].valves[vi].stretch].len())
    });
    for (si, vi) in order {
        let sd = sides[si];
        let v = &sd.valves[vi];
        let Some((h, z)) = v.product else { continue };
        let ks: Vec<usize> = sd.below[v.stretch]
            .iter()
            .filter_map(|&t| rads.iter().position(|r| r.0 == sd.tree.terminals[t].id))
            .collect();
        if ks.is_empty() {
            continue;
        }
        let worst = ks.iter().map(|&k| open[k] + applied[k]).fold(0.0, f64::max);
        let excess = (m - worst).max(0.0) / 1000.0;
        let q = sd.q[v.stretch] * 3.6;
        let pre = h.presets_of(z);
        let kv_max = pre.iter().map(|x| x.1).fold(0.0, f64::max);
        let base = herzvalves::dp_kpa(q, kv_max);
        let target = base + excess;
        let Some(p) = herzvalves::pick(pre, q, target) else {
            continue;
        };
        for &k in &ks {
            applied[k] += (p.dp_kpa - base).max(0.0) * 1000.0;
        }
        out.presets.push(PresetRow {
            valve: v.id,
            product: h.name,
            dn: z.dn,
            code: z.code,
            flow_m3h: q,
            target_kpa: target,
            kv_req: p.kv_req,
            preset: p.preset,
            kv: p.kv,
            dp_kpa: p.dp_kpa,
            note: if p.under {
                PresetNote::Under
            } else if p.open {
                PresetNote::Open
            } else {
                PresetNote::None
            },
        });
    }
    // the critical circuit and what is left to throttle
    // the critical circuit is the worst before throttling; a presetting
    // throttles at least what is asked, so the pump takes the most after
    let crit = (0..rads.len()).max_by(|&a, &b| open[a].total_cmp(&open[b]));
    let top = (0..rads.len())
        .map(|k| open[k] + applied[k])
        .fold(0.0, f64::max);
    for (k, r) in rads.iter().enumerate() {
        let (a, b, returned) = circuit(k, true);
        out.radiators.push(RadiatorResult {
            id: r.0,
            name: r.1.clone(),
            power_w: r.2,
            flow_ls: flow_of(r.0),
            supply_pa: a,
            return_pa: b,
            circuit_pa: open[k] + applied[k],
            throttle_pa: top - (open[k] + applied[k]),
            critical: crit == Some(k),
            returned,
        });
    }
    out.critical_pa = top;
    let left: Vec<f64> = (0..rads.len())
        .map(|k| top - (open[k] + applied[k]))
        .collect();
    out.proposed = propose(model, &rads, &manifolds, &sides, &left);
    out.pump_kpa = (top / 1000.0 + s.source_kpa) * (1.0 + s.reserve_pct / 100.0);
    out.pump_m = out.pump_kpa * 1000.0 / (mean.rho * hydraulics::G);
    out.pump = crate::circpump::select_for(
        crate::circpump::Duty::Heating,
        None,
        rads.iter().map(|r| flow_of(r.0)).sum::<f64>() * 3.6,
        out.pump_m,
    );
    out.power_w = rads.iter().map(|r| r.2).sum();
    out.manifolds = manifolds.clone();
    out.flow_ls = rads.iter().map(|r| flow_of(r.0)).sum();
    out.source_pump = source_pump(
        model,
        out.flow_ls,
        top / 1000.0 * (1.0 + s.reserve_pct / 100.0),
    );
    // the pipes
    let crit_id = crit.map(|k| rads[k].0);
    for (si, sd) in sides.iter().enumerate() {
        let code = if si == 0 { "UKP" } else { "UKS" };
        let crit_way = crit_id
            .and_then(|id| sd.terminal_of(id))
            .map_or_else(Vec::new, |h| sd.way(h));
        for (id, parts) in sd.tree.by_pipe() {
            let big = parts
                .iter()
                .copied()
                .max_by(|&a, &b| sd.q[a].total_cmp(&sd.q[b]))
                .unwrap_or(parts[0]);
            let st = &sd.tree.stretches[big];
            let ty = crate::pipe_types::by_id(&st.pipe.pipe_type);
            let size = ty.map_or_else(
                || format!("{}", st.pipe.nominal_mm),
                |t| t.size_label(st.pipe.nominal_mm, None),
            );
            let (proposed, proposed_mm) = sd.pick[big]
                .map_or((size.clone(), st.pipe.nominal_mm), |k| {
                    (sd.sizes[big][k].2.clone(), sd.sizes[big][k].0)
                });
            let vmax = if sd.below[big].len() <= 1 {
                s.vmax_branch
            } else {
                s.vmax_main
            };
            out.pipes.push(PipeResult {
                id,
                code: code.into(),
                flow_ls: sd.q[big],
                radiators: sd.below[big].len(),
                size,
                proposed,
                proposed_mm,
                velocity_ms: sd.loss[big].1,
                r_pa_m: sd.loss[big].0,
                loss_pa: parts.iter().map(|&p| sd.loss[p].2).sum(),
                critical: parts.iter().any(|p| crit_way.contains(p)),
                too_fast: sd.loss[big].1 > vmax + 1e-6,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::catalogue::radiators::{Panel, PanelKind};
    use creabim_core::fixture;
    use creabim_core::mep::Pipe;
    use creabim_core::{Document, Element, Transaction};
    use glam::DVec2;

    /// Two radiators on a supply and a return from a boiler's corner, the
    /// far one larger; each supply branch with a TS-98-V on HERZ pipes.
    fn house() -> (Document, Vec<ElementId>, Vec<ElementId>) {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let mut rads = vec![];
        for (x, len) in [(2.0, 800), (8.0, 1600)] {
            let p = Panel {
                kind: PanelKind::ALL[2],
                height: 600,
                length: len,
                range: 0,
            };
            let (tx, id) = creabim_core::objects::place(
                doc.model(),
                &p.object(),
                level,
                DVec2::new(x, 1.0),
                0.0,
            );
            doc.commit(tx).unwrap();
            rads.push(id);
        }
        let ty = crate::pipe_types::by_id("HERZ").unwrap();
        let z = ty.size(20.0).unwrap().clone();
        let pipe = |code: &str, a: DVec3, b: DVec3| {
            Element::new(
                "pipe",
                ElementKind::Pipe(Pipe {
                    level,
                    system: code.into(),
                    start: a,
                    end: b,
                    pipe_type: ty.id.clone(),
                    nominal_mm: z.nominal_mm,
                    outer_mm: z.outer_mm,
                    inner_mm: z.inner_mm,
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
        let mut tx = Transaction::new("heating");
        let mut valves = vec![];
        for (kind, code, y) in [(ConnKind::UKP, "UKP", 0.2), (ConnKind::UKS, "UKS", 0.3)] {
            // a main along y from x = 0 (the boiler's side, lowest end)
            let start = DVec3::new(0.0, y, -0.2);
            tx = tx.insert(pipe(code, start, DVec3::new(0.0, y, 0.1)));
            let mut at = DVec3::new(0.0, y, 0.1);
            for &r in &rads {
                let e = doc.model().get(r).unwrap();
                let c = fixture::connectors(doc.model(), e)
                    .into_iter()
                    .find(|c| c.kind == kind)
                    .unwrap()
                    .at;
                let tee = DVec3::new(c.x, y, 0.1);
                tx = tx.insert(pipe(code, at, tee));
                let up = pipe(code, tee, DVec3::new(c.x, y, c.z));
                let up_id = up.id;
                tx = tx.insert(up).insert(pipe(code, DVec3::new(c.x, y, c.z), c));
                if code == "UKP" {
                    let v = Valve::new(up_id, 0.5, "termostaticky");
                    let ve = Element::new("TS", ElementKind::Valve(v));
                    valves.push(ve.id);
                    tx = tx.insert(ve);
                }
                at = tee;
            }
        }
        doc.commit(tx).unwrap();
        (doc, rads, valves)
    }

    #[test]
    fn the_far_circuit_is_critical_and_the_near_valve_throttles_the_rest() {
        let (doc, rads, valves) = house();
        let s = HeatSettings::default();
        let r = run(doc.model(), &s).expect("heating");
        assert_eq!(r.radiators.len(), 2, "{r:?}");
        assert_eq!((r.no_power, r.no_return, r.unreached), (0, false, 0));
        assert!(r.radiators.iter().all(|x| x.returned && x.power_w > 0.0));
        let of = |id| r.radiators.iter().find(|x| x.id == id).unwrap();
        let (near, far) = (of(rads[0]), of(rads[1]));
        assert!(far.critical && !near.critical, "{r:#?}");
        assert!(far.supply_pa > near.supply_pa);
        // 55/45 °C: the flow carries the output at 10 K
        let want = Fluid::water(50.0).flow_for_power(far.power_w, 10.0);
        assert!((far.flow_ls - want).abs() < 1e-12);
        // both thermostatic valves preset; the near one throttles more
        assert_eq!(r.presets.len(), 2, "{:?}", r.presets);
        let pv = |id| r.presets.iter().find(|p| p.valve == id).unwrap();
        let (pn, pf) = (pv(valves[0]), pv(valves[1]));
        assert_eq!(pn.product, herzvalves::by_id("HZ-TS98V").unwrap().name);
        assert!(
            pn.kv < pf.kv || pf.note == PresetNote::Open,
            "{pn:?} {pf:?}"
        );
        // what is left to throttle is within a presetting step
        assert!(
            near.throttle_pa >= -1e-6 && near.throttle_pa < 3000.0,
            "{near:?}"
        );
        assert!(r.pump_kpa > s.source_kpa + s.terminal_kpa);
        assert!(r.pipes.iter().all(|p| !p.too_fast));
    }

    #[test]
    fn a_balancing_valve_goes_as_high_as_its_branch_needs_one() {
        // 0 main ─ 1 riser A (terminals 0, 1 on 2 and 3) ─ 4 riser B (terminal 2)
        let parent = [None, Some(0), Some(1), Some(1), Some(0)];
        let below = vec![vec![0, 1, 2], vec![0, 1], vec![0], vec![1], vec![2]];
        // both on riser A need one: one valve on the riser
        assert_eq!(
            balance_points(&parent, &below, &[2, 3], &[true, true, false]),
            vec![1]
        );
        // one of them only: on its own branch
        assert_eq!(
            balance_points(&parent, &below, &[2], &[true, false, false]),
            vec![2]
        );
        // all of them: on the main, once
        assert_eq!(
            balance_points(&parent, &below, &[2, 3, 4], &[true, true, true]),
            vec![0]
        );
        // a house whose valves' presettings balance it needs none
        let (doc, _, _) = house();
        let r = run(doc.model(), &HeatSettings::default()).unwrap();
        assert!(r.proposed.is_empty(), "{:?}", r.proposed);
    }

    #[test]
    fn an_air_vent_on_the_main_adds_its_tee_to_the_circuits_beyond_it() {
        let (mut doc, rads, _) = house();
        let s = HeatSettings::default();
        let far = |doc: &Document| {
            let r = run(doc.model(), &s).unwrap();
            r.radiators
                .iter()
                .find(|x| x.id == rads[1])
                .unwrap()
                .supply_pa
        };
        let before = far(&doc);
        // the supply main between the two radiators' tees
        let main = doc
            .model()
            .iter()
            .find(|e| match &e.kind {
                ElementKind::Pipe(p) => p.system == "UKP" && p.start.x > 1.0 && p.length() > 3.0,
                _ => false,
            })
            .unwrap()
            .id;
        let v = Element::new(
            "O",
            ElementKind::Valve(Valve::new(main, 0.5, "odvzdusnenie")),
        );
        doc.commit(Transaction::new("vent").insert(v)).unwrap();
        let after = far(&doc);
        // HERZ gives the tee straight through its ζ
        assert!(after > before + 1.0, "{before} {after}");
    }
}
