//! The heating's pressure expansion vessel with a membrane, by STN EN
//! 12828 + A1:2014, Annex D (George 2026-11-29: sized by the water in
//! the system, and the heat source's built-in vessel checked):
//!
//! - the water in the system V_system: the underfloor loops, the pipes
//!   to the radiators and to the manifold, the radiators (KORADO's water
//!   contents), the heat source and what else is typed;
//! - V_ex = V_system · e, e = 1 − ρ(θmax)/ρ(θmin) (D.1);
//! - the water reserve V_wr: a vessel up to 15 l 20 % of its volume, a
//!   larger one 0,5 % of V_system but at least 3 l;
//! - V_N,min = (V_ex + V_wr,min) · (p_fin + 1)/(p_fin − p_0) (D.2);
//! - p_0 ≥ p_st + p_v + 0,2 bar (D.1 e), p_fin ≤ the safety valve's
//!   setting less its closing difference, 0,5 bar for an "H" valve
//!   (E.4.6);
//! - the vessels chosen: Σ V_N ≥ V_N,min (D.4, D.5), p_ini (D.6) at
//!   least p_0 + 0,3 bar (D.7), the filling pressure p_fil (D.8).
//!
//! Pressures are gauge, bar. Water's density by Kell's equation (G. S.
//! Kell, J. Chem. Eng. Data 20 (1975) 97–105), the norm giving none.

use crate::floorheat;
use creabim_core::catalogue::heat::{self, HeatKind};
use creabim_core::catalogue::radiators::Heater;
use creabim_core::mep::SystemKind;
use creabim_core::{ElementId, ElementKind, Model};
use serde::{Deserialize, Serialize};

/// The window's settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The heat source's highest set temperature, °C.
    pub theta_max: f64,
    /// The system's lowest permissible temperature, °C.
    pub theta_min: f64,
    /// The water's mean temperature when filled, °C.
    pub theta_fil: f64,
    /// The static height from the vessel to the system's highest point, m.
    pub h_st: f64,
    /// The safety valve's setting, bar, and its closing difference, bar.
    pub p_sv: f64,
    pub closing: f64,
    /// Added to the static pressure for p_0, bar (D.1 e: at least 0,2).
    pub margin: f64,
    /// The vessel's gas precharge p_0 as set, bar; none for the least.
    pub p0: Option<f64>,
    /// The heat source's water, l, typed where the maker gives none.
    pub source_l: Option<f64>,
    /// Other water (cylinder coil, buffer tank, ...), l.
    pub other_l: f64,
    /// An added vessel beside the built-in one, l.
    pub added_l: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theta_max: 65.0,
            theta_min: 10.0,
            theta_fil: 10.0,
            h_st: 3.0,
            p_sv: 3.0,
            closing: 0.5,
            margin: 0.2,
            p0: None,
            source_l: None,
            other_l: 0.0,
            added_l: 0.0,
        }
    }
}

/// Water's density, kg/m³, at `t` °C (Kell 1975, 0 to 150 °C).
pub fn rho(t: f64) -> f64 {
    let t = t.clamp(0.0, 150.0);
    (999.83952 + 16.945176 * t - 7.9870401e-3 * t * t - 46.170461e-6 * t.powi(3)
        + 105.56302e-9 * t.powi(4)
        - 280.54253e-12 * t.powi(5))
        / (1.0 + 16.879850e-3 * t)
}

/// One part of the system's water.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub name: String,
    pub litres: f64,
    /// Where it comes from, or what is missing.
    pub note: String,
    /// Its value is not known (the maker gives none): typed or left out.
    pub unknown: bool,
}

/// The vessel worked out.
#[derive(Clone, Debug, PartialEq)]
pub struct Vessel {
    pub parts: Vec<Part>,
    pub v_system: f64,
    pub e: f64,
    pub v_ex: f64,
    pub p_st: f64,
    pub p_v: f64,
    pub p0_min: f64,
    pub p0: f64,
    pub p_fin: f64,
    /// The least nominal volume and the water reserve it takes, l.
    pub vn_min: f64,
    pub vwr_min: f64,
    /// The heat source's built-in vessel and its name, l.
    pub built_in: Option<(f64, String)>,
    /// The vessels chosen, l, and their water reserve, l.
    pub vn: f64,
    pub vwr: f64,
    pub p_ini: f64,
    pub p_fil: f64,
    /// Σ V_N ≥ V_N,min; p_ini ≥ p_0 + 0,3 bar; p_0 not under the least.
    pub size_ok: bool,
    pub ini_ok: bool,
    pub p0_ok: bool,
    /// D.1 f): at p_ini the gauge pressure at the system's highest point
    /// (p_ini − p_st) is over 0,5 bar; the membrane vessel's p_ini ≥
    /// p_0 + 0,3 bar reaches it when p_0 is at least p_st + 0,2 bar.
    pub top_ok: bool,
    /// p_fin ≤ p_0: no vessel can do.
    pub impossible: bool,
}

impl Vessel {
    pub fn ok(&self) -> bool {
        self.size_ok && self.ini_ok && self.p0_ok && self.top_ok && !self.impossible
    }
    /// How much more vessel is needed beside the built-in one, l.
    pub fn more_l(&self) -> f64 {
        (self.vn_min - self.vn).max(0.0)
    }
}

/// `v` with `d` decimals and a decimal comma.
fn num(v: f64, d: usize) -> String {
    format!("{v:.d$}").replace('.', ",")
}

fn area_m2(inner_mm: f64) -> f64 {
    std::f64::consts::PI / 4.0 * (inner_mm / 1000.0).powi(2)
}

/// The heat source standing in the model: its object, kind and size.
fn heat_source(model: &Model) -> Option<(ElementId, HeatKind, u32)> {
    model.iter().find_map(|e| {
        if !matches!(e.kind, ElementKind::Object(_)) {
            return None;
        }
        let key = creabim_core::objects::type_of(model, e)?
            .catalogue
            .clone()?;
        let (k, size) = heat::of_key(&key)?;
        matches!(
            k,
            HeatKind::HpIndoorMidea
                | HeatKind::HpIndoorMideaTank190
                | HeatKind::HpIndoorMideaTank240
                | HeatKind::HpIndoor
                | HeatKind::HpIndoorCylinder
                | HeatKind::Boiler
                | HeatKind::BoilerCombi
        )
        .then_some((e.id, k, size))
    })
}

fn plan_at(model: &Model, id: ElementId) -> Option<glam::DVec2> {
    match &model.get(id)?.kind {
        ElementKind::Object(o) => Some(o.to_plan(glam::DVec2::ZERO)),
        _ => None,
    }
}

/// The parts of the heating's water.
pub fn parts(model: &Model, s: &Settings) -> Vec<Part> {
    let mut out = vec![];
    // the pipes drawn in the heating systems
    let mut drawn = 0.0;
    for e in model.iter() {
        let ElementKind::Pipe(p) = &e.kind else {
            continue;
        };
        // the underfloor heating's are in its circuits' water below
        if creabim_core::mep::is_ufh(e) {
            continue;
        }
        let heating = creabim_core::mep::systems().iter().any(|d| {
            d.code == p.system
                && matches!(
                    d.kind,
                    SystemKind::HeatingSupply | SystemKind::HeatingReturn
                )
        });
        if heating && p.inner_mm > 0.0 {
            drawn += p.start.distance(p.end) * area_m2(p.inner_mm) * 1000.0;
        }
    }
    let has_drawn = drawn > 0.0;
    if has_drawn {
        out.push(Part {
            name: "Potrubie vykurovania (nakreslené)".into(),
            litres: drawn,
            note: "dĺžka × vnútorný prierez rúrky".into(),
            unknown: false,
        });
    }
    // the underfloor heating as last designed
    let ufh = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()));
    if ufh {
        let fs: floorheat::Settings =
            creabim_core::results::settings_of(model, "floorheat").unwrap_or_default();
        let o = floorheat::heat_opts(model);
        let d = floorheat::design(model, &o, &fs);
        let b = floorheat::balance_of(model, &d, &fs);
        out.push(Part {
            name: "Okruhy podlahového vykurovania".into(),
            litres: b.all.water_l,
            note: format!(
                "{} m rúrky {} (s prípojkami k rozdeľovaču)",
                num(b.all.pipe_m, 1),
                d.pipe.as_ref().map_or(String::new(), |p| p.name.clone())
            ),
            unknown: false,
        });
        if !has_drawn {
            let mut rad = 0.0;
            let mut rad_m = 0.0;
            let mut feed = 0.0;
            let mut feed_m = 0.0;
            let source = heat_source(model).and_then(|(id, _, _)| plan_at(model, id));
            for m in &d.manifolds {
                for r in &m.radiators {
                    if let Some(p) = &r.pipe {
                        rad += r.length * area_m2(p.pipe.inner_mm) * 1000.0;
                        rad_m += r.length;
                    }
                }
                // from the heat source to the manifold and back, as the
                // radiators' ways are taken: as the crow flies × 1,2
                let at = m.element.and_then(|id| plan_at(model, id));
                if let (Some(a), Some(b), Some(p)) = (source, at, &m.feed) {
                    let len = 2.0 * 1.2 * a.distance(b);
                    feed += len * area_m2(p.pipe.inner_mm) * 1000.0;
                    feed_m += len;
                }
            }
            if rad > 0.0 {
                out.push(Part {
                    name: "Prípojky radiátorov z rozdeľovača".into(),
                    litres: rad,
                    note: format!("{} m tam a späť", num(rad_m, 1)),
                    unknown: false,
                });
            }
            if feed > 0.0 {
                out.push(Part {
                    name: "Prívod a spiatočka zdroj – rozdeľovač".into(),
                    litres: feed,
                    note: format!("{} m tam a späť", num(feed_m, 1)),
                    unknown: false,
                });
            }
        }
    }
    // the radiators, by KORADO's water contents
    let mut rad_l = 0.0;
    let mut count = 0;
    let mut missing = 0;
    // whose catalogues the water contents are from
    let mut makers: Vec<&str> = vec![];
    for e in model.iter() {
        if !matches!(e.kind, ElementKind::Object(_)) {
            continue;
        }
        let Some(h) = creabim_core::objects::type_of(model, e)
            .and_then(|t| t.catalogue.as_deref())
            .and_then(Heater::of_key)
        else {
            continue;
        };
        let maker = match h {
            Heater::Panel(p) => p.range().maker.as_str(),
            Heater::Towel(_) => "KORADO",
        };
        if !makers.contains(&maker) {
            makers.push(maker);
        }
        match h.water_l() {
            Some(l) => {
                rad_l += l;
                count += 1;
            }
            None => missing += 1,
        }
    }
    if count + missing > 0 {
        out.push(Part {
            name: format!("Vykurovacie telesá ({count} ks)"),
            litres: rad_l,
            note: if missing > 0 {
                format!("{}; {missing} ks bez údaja o objeme", makers.join(", "))
            } else {
                format!("vodný objem podľa katalógu {}", makers.join(", "))
            },
            unknown: missing > 0,
        });
    }
    // the heat source
    if let Some((_, k, size)) = heat_source(model) {
        let known = match k {
            HeatKind::HpIndoorMidea => Some((
                creabim_core::catalogue::midea::hydrobox(size).water.1,
                "Midea, objem vody v jednotke (horná hodnota)".to_string(),
            )),
            _ => None,
        };
        let name = heat::describe(k, size).name;
        match (s.source_l, known) {
            (Some(l), _) => out.push(Part {
                name,
                litres: l,
                note: "zadané ručne".into(),
                unknown: false,
            }),
            (None, Some((l, note))) => out.push(Part {
                name,
                litres: l,
                note,
                unknown: false,
            }),
            (None, None) => out.push(Part {
                name,
                litres: 0.0,
                note: "výrobca objem vody neuvádza: zadajte ho".into(),
                unknown: true,
            }),
        }
    }
    if s.other_l > 0.0 {
        out.push(Part {
            name: "Ďalší objem (výmenník zásobníka, akumulácia...)".into(),
            litres: s.other_l,
            note: "zadané ručne".into(),
            unknown: false,
        });
    }
    out
}

/// The heat source's built-in expansion vessel, l, and its name.
pub fn built_in(model: &Model) -> Option<(f64, String)> {
    let (_, k, size) = heat_source(model)?;
    let l = match k {
        HeatKind::HpIndoorMidea => creabim_core::catalogue::midea::hydrobox(size).expansion?,
        HeatKind::HpIndoorMideaTank190 | HeatKind::HpIndoorMideaTank240 => 8.0,
        _ => return None,
    };
    Some((l, heat::describe(k, size).name))
}

/// The water reserve a vessel of `vn` l takes (D.2): 20 % of a vessel
/// up to 15 l, else 0,5 % of the system's water but at least 3 l.
pub fn reserve(vn: f64, v_system: f64) -> f64 {
    if vn <= 15.0 {
        0.2 * vn
    } else {
        (0.005 * v_system).max(3.0)
    }
}

/// The vessel for the system's water `v_system` l.
pub fn size(v_system: f64, built: Option<(f64, String)>, s: &Settings) -> Vessel {
    let e = 1.0 - rho(s.theta_max) / rho(s.theta_min);
    let v_ex = v_system * e;
    let p_st = s.h_st * rho(s.theta_min) * 9.81 / 1e5;
    // the vapour's gauge pressure: none at or under 100 °C
    let p_v = 0.0;
    let p0_min = p_st + p_v + s.margin;
    let p0 = s.p0.unwrap_or((p0_min * 10.0).ceil() / 10.0);
    let p_fin = s.p_sv - s.closing;
    let impossible = p_fin <= p0;
    let k = if impossible {
        f64::INFINITY
    } else {
        (p_fin + 1.0) / (p_fin - p0)
    };
    // D.2 with the reserve of a small vessel (20 % of itself) where it
    // comes out at most 15 l, else of a large one
    let small = if 1.0 - 0.2 * k > 0.0 {
        Some(v_ex * k / (1.0 - 0.2 * k))
    } else {
        None
    };
    let (vn_min, vwr_min) = match small {
        Some(v) if v <= 15.0 => (v, 0.2 * v),
        _ => {
            let w = (0.005 * v_system).max(3.0);
            ((v_ex + w) * k, w)
        }
    };
    let vn = built.as_ref().map_or(0.0, |b| b.0) + s.added_l;
    let vwr = reserve(vn, v_system);
    let p_ini = if vn > 0.0 {
        (p_fin + 1.0) / (1.0 + v_ex / vn * (p_fin + 1.0) / (p0 + 1.0)) - 1.0
    } else {
        f64::NAN
    };
    let e_fil = 1.0 - rho(s.theta_fil) / rho(s.theta_min);
    let p_fil = if vn > 0.0 {
        vn * (p0 + 1.0) / (vn - v_system * e_fil - vwr) - 1.0
    } else {
        f64::NAN
    };
    Vessel {
        parts: vec![],
        v_system,
        e,
        v_ex,
        p_st,
        p_v,
        p0_min,
        p0,
        p_fin,
        vn_min,
        vwr_min,
        built_in: built,
        vn,
        vwr,
        p_ini,
        p_fil,
        size_ok: vn >= vn_min - 1e-9,
        ini_ok: p_ini >= p0 + 0.3 - 1e-9,
        p0_ok: p0 >= p0_min - 1e-9,
        // the least the membrane rule gives counts as meeting it
        top_ok: !p_ini.is_finite() || p_ini - p_st > 0.5 - 1e-9,
        impossible,
    }
}

/// The vessel for the model's heating.
pub fn design(model: &Model, s: &Settings) -> Vessel {
    let parts = parts(model, s);
    let v_system = parts.iter().map(|p| p.litres).sum();
    let mut v = size(v_system, built_in(model), s);
    v.parts = parts;
    v
}

/// What the window writes to the model: on the heat source and for the
/// heating system.
pub fn results(model: &Model, v: &Vessel) -> creabim_core::results::ResultSet {
    use creabim_core::results::{CalcValue as V, ResultSet};
    let mut set = ResultSet::new("expvessel", "Expanzná nádoba", "STN EN 12828 + A1");
    let l = |x: f64| format!("{} l", num(x, 1));
    let bar = |x: f64| format!("{} bar", num(x, 2));
    let mut vals = vec![
        V::text("v_system", "Objem vody v sústave", l(v.v_system)),
        V::text("v_ex", "Zväčšenie objemu Vex", l(v.v_ex)),
        V::text("p0", "Začiatočný tlak p0 (predplnenie)", bar(v.p0)),
        V::text("p_fin", "Konečný tlak pfin", bar(v.p_fin)),
        V::text("vn_min", "Minimálny menovitý objem VN,min", l(v.vn_min)),
        V::text("vn", "Expanzné nádoby spolu", l(v.vn)),
    ];
    if v.p_ini.is_finite() {
        vals.push(V::text("p_ini", "Začiatočný tlak pini", bar(v.p_ini)));
    }
    if v.p_fil.is_finite() {
        vals.push(V::text("p_fil", "Plniaci tlak pfil", bar(v.p_fil)));
    }
    vals.push(V::flag("ok", "Vyhovuje", v.ok()));
    if let Some((id, _, _)) = heat_source(model) {
        set.put(id, vals.clone());
    }
    set.put_system("UK", vals);
    set
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D.1 f): p_ini − p_st must be over 0,5 bar; a precharge typed
    /// under p_st + 0,2 bar fails it even with p_ini ≥ p_0 + 0,3 bar.
    #[test]
    fn the_highest_point_keeps_half_a_bar() {
        let s = Settings::default();
        let v = size(100.0, Some((50.0, "x".into())), &s);
        assert!(v.top_ok && v.p_ini - v.p_st >= 0.5 - 1e-9, "{v:?}");
        let low = Settings {
            p0: Some(v.p_st),
            ..Settings::default()
        };
        // a 4,9 l vessel: p_ini 0,70 ≥ p_0 + 0,3, but 0,41 bar at the top
        let w = size(100.0, Some((4.9, "x".into())), &low);
        assert!(w.ini_ok, "{w:?}");
        assert!(!w.top_ok && !w.ok(), "{w:?}");
    }

    #[test]
    fn water_is_densest_near_four_degrees() {
        assert!((rho(4.0) - 999.97).abs() < 0.01);
        assert!((rho(65.0) - 980.55).abs() < 0.05);
        assert!(rho(10.0) < rho(4.0));
    }

    #[test]
    fn a_vessel_follows_annex_d() {
        let s = Settings::default();
        // 150 l, built-in 8 l
        let v = size(150.0, Some((8.0, "x".into())), &s);
        let e = 1.0 - rho(65.0) / rho(10.0);
        assert!((v.v_ex - 150.0 * e).abs() < 1e-9);
        // p0 = 3 m of water (0,29 bar) + 0,2 bar, rounded up
        assert!((v.p0 - 0.5).abs() < 1e-9, "{}", v.p0);
        assert!((v.p_fin - 2.5).abs() < 1e-9);
        // D.2 for a small vessel solved for its own 20 % reserve
        let k = 3.5 / 2.0;
        assert!((v.vn_min - v.v_ex * k / (1.0 - 0.2 * k)).abs() < 1e-9);
        assert!((v.vn_min - (v.v_ex + 0.2 * v.vn_min) * k).abs() < 1e-9);
        // D.6
        let p_ini = 3.5 / (1.0 + v.v_ex / 8.0 * 3.5 / 1.5) - 1.0;
        assert!((v.p_ini - p_ini).abs() < 1e-9);
        // a large system wants more than 15 l: the large reserve
        let v = size(1000.0, None, &s);
        assert!(v.vn_min > 15.0);
        assert!((v.vwr_min - 5.0).abs() < 1e-9);
        assert!(!v.size_ok);
    }
}
