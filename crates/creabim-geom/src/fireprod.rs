//! The fire risk and the fire safety grade of the zones of a production
//! building and of a building of agricultural production, the way
//! STN 92 0201-1 and STN 92 0201-2 work them out:
//!
//! - the equivalent fire duration τe of the zone's mean fire load
//!   (STN 92 0201-1, 5.6.5): the probable fire duration τ = 0,8·p·k1/vv
//!   (20), the burning rate vv = γ·F0·k3 (31), the ventilation parameter
//!   F0 = Σ So·√ho / Sk (25), the area factor k3 = Sk/S (26), the factor
//!   k1 of the heat value (24, annex G), the converted ventilation
//!   parameter F1 = k4·F0·K (27) and table F.1;
//! - a zone without fire risk by 5.2.3;
//! - the grade by table 1 of STN 92 0201-2 from τe·k8, k8 = k5·k6/2,4
//!   (3), k5 = √npn or √np (STN 92 0201-1 (53), (54)), k6 by 6.6.
//!
//! The simplified equation (19) is not used: 5.6.2 lets either be used
//! and 5.6.5 holds without its conditions. Concentrated fire loads
//! (5.6.6, τem) are not worked out: such a zone says so and gets no
//! grade. Every value of the norms is read from the designer's
//! parameter files; the program has the procedure only.

use crate::firerisk::{table, ZoneRisk};
use creabim_core::fireparams::{self, ParamTable};
use creabim_core::firesetup::Kind;
use creabim_core::room;
use creabim_core::{ElementId, ElementKind, Model};
use glam::DVec2;

/// Single values of the procedure by key: kp1n, kp2n, kp1s, kp2s
/// (annex G), k4 (5.9.7), K_default (5.9.10), fo_closed (5.9.4), fo_min,
/// fo_max (5.9.11), tau_share (20), no_risk_te and no_risk_groups
/// (5.2.3), k6_N, k6_Za, k6_Zb, k6_Ha, k6_Hb (6.6), k8_div and k8_max
/// (STN 92 0201-2, 3.2.1), storeys_low (table 1).
pub const FIRE_PRODUCTION: &str = "fire_production";
/// Table F.1: rows by τ (min, key), columns by F1 or F2 (m^½, the
/// column names), τe in min.
pub const FIRE_EQUIV_TIME: &str = "fire_equiv_time";
/// Table 3: the factor γ of the burning rate by F0.
pub const FIRE_GAMMA: &str = "fire_gamma";
/// Annex I, table I.1: the groups of establishments with Ki, p1, p2.
pub const FIRE_GROUPS: &str = "fire_groups";
/// STN 92 0201-2, table 1: by the storeys of the building (key: up to
/// that many, 99 over), the greatest τe·k8 of grades I to V (columns
/// g1 to g5; "nad" with no bound, "-" not used).
pub const FIRE_GRADE_PROD: &str = "fire_grade_prod";

/// The production tables a zone needs.
pub const TABLES: [&str; 5] = [
    FIRE_PRODUCTION,
    FIRE_EQUIV_TIME,
    FIRE_GAMMA,
    FIRE_GROUPS,
    FIRE_GRADE_PROD,
];

/// Is the building one whose zones are worked out here (production and
/// agricultural production; a store in a one-storey building has its
/// own procedure, 5.1.3)?
pub fn applies(model: &Model) -> bool {
    matches!(
        crate::firecheck::setup(model).kind,
        Kind::Industrial | Kind::Agricultural
    ) && !crate::firerisk::by_0802(model)
}

fn value(t: Option<&ParamTable>, key: &str) -> Option<f64> {
    fireparams::number(t?.cell(key, "value"))
}

/// A production zone's equivalent fire duration and how it was found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProdRisk {
    /// The surface of the bounding structures Sk, m² (5.9.5).
    pub sk: f64,
    pub k3: f64,
    /// F0 as worked out and as taken (5.9.4, 5.9.11).
    pub fo: f64,
    pub k1: f64,
    /// K and whether some room had no group (taken 1,6 by 5.9.10).
    pub k: f64,
    pub k_assumed: bool,
    pub gamma: f64,
    pub vv: f64,
    pub tau: f64,
    pub f1: f64,
    /// τe, min.
    pub te: Option<f64>,
    /// Rooms without a group of establishments.
    pub no_group: Vec<ElementId>,
    /// The groups 6 and 7 (5.2.3 d)) found in it.
    pub heavy: bool,
    /// A room has a concentrated fire load (5.6.6 not worked out).
    pub concentrated: bool,
    /// Without fire risk by 5.2.3.
    pub no_risk: bool,
    pub missing: Vec<String>,
}

/// The surface of the walls bounding the zone, m²: each room's edges
/// whose other side is no room of the same zone on the same storey,
/// times the room's height.
fn bounding_walls(model: &Model, rooms: &[ElementId]) -> f64 {
    let shapes: Vec<(ElementId, Vec<DVec2>, f64)> = rooms
        .iter()
        .filter_map(|&id| {
            let ElementKind::Room(r) = &model.get(id)?.kind else {
                return None;
            };
            let s = room::shape(model, id)?;
            Some((r.level, s.outline, room::height(model, r)))
        })
        .collect();
    let mut sum = 0.0;
    for (i, (level, outline, h)) in shapes.iter().enumerate() {
        let n = outline.len();
        for j in 0..n {
            let (a, b) = (outline[j], outline[(j + 1) % n]);
            let len = (b - a).length();
            if len < 1e-6 {
                continue;
            }
            let mid = (a + b) / 2.0;
            let d = (b - a) / len;
            let mut out = DVec2::new(d.y, -d.x);
            if creabim_core::polygon::contains(outline, mid + out * 0.05) {
                out = -out;
            }
            let inner = shapes.iter().enumerate().any(|(k, (lv, o, _))| {
                k != i
                    && lv == level
                    && (1..=8)
                        .any(|s| creabim_core::polygon::contains(o, mid + out * (s as f64 * 0.1)))
            });
            if !inner {
                sum += len * h;
            }
        }
    }
    sum
}

/// Linear between the rows (key, value) of a two-column table, held at
/// its ends.
fn line(rows: &[(f64, f64)], x: f64) -> Option<f64> {
    let first = rows.first()?;
    if x <= first.0 {
        return Some(first.1);
    }
    for w in rows.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        if x <= x1 {
            let t = if x1 > x0 { (x - x0) / (x1 - x0) } else { 0.0 };
            return Some(y0 + (y1 - y0) * t);
        }
    }
    rows.last().map(|r| r.1)
}

/// Table F.1 at τ and F, linear between its rows and columns (its note
/// b)); under the first row the first row (note a)), over the last the
/// last ("≥ 600").
pub fn equiv_time(t: &ParamTable, tau: f64, f: f64) -> Option<f64> {
    let cols: Vec<(usize, f64)> = t
        .columns
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, c)| fireparams::number(c).map(|v| (i, v)))
        .collect();
    let rows: Vec<(f64, &Vec<String>)> = t
        .rows
        .iter()
        .filter_map(|r| fireparams::number(r.first()?).map(|k| (k, r)))
        .collect();
    if cols.is_empty() || rows.is_empty() {
        return None;
    }
    let at_row = |r: &Vec<String>| -> Option<f64> {
        let pts: Vec<(f64, f64)> = cols
            .iter()
            .filter_map(|&(i, v)| fireparams::number(r.get(i)?).map(|y| (v, y)))
            .collect();
        line(&pts, f)
    };
    let pts: Vec<(f64, f64)> = rows
        .iter()
        .filter_map(|(k, r)| at_row(r).map(|y| (*k, y)))
        .collect();
    line(&pts, tau)
}

fn pairs(t: &ParamTable) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = t
        .rows
        .iter()
        .filter_map(|r| {
            Some((
                fireparams::number(r.first()?)?,
                fireparams::number(r.get(1)?)?,
            ))
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// The equivalent fire duration of a production zone; none where the
/// building is not one (see [`applies`]).
pub fn zone(model: &Model, z: &ZoneRisk) -> Option<ProdRisk> {
    if !applies(model) {
        return None;
    }
    let mut out = ProdRisk::default();
    let t = table(model, FIRE_PRODUCTION);
    for id in TABLES {
        if table(model, id).is_none() {
            out.missing.push(id.to_string());
        }
    }
    let groups = table(model, FIRE_GROUPS);
    let v = |k: &str| value(t, k);
    // K (30) by the rooms' groups, 1,6 where none (5.9.10); groups 6, 7
    let k_default = v("K_default");
    let heavy_list: Vec<String> = t
        .map(|t| t.cell("no_risk_groups", "value"))
        .unwrap_or_default()
        .split([';', ','])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let (mut ks, mut s_all) = (0.0, 0.0);
    for &id in &z.rooms {
        let Some(e) = model.get(id) else { continue };
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        let Some(shape) = room::shape(model, id) else {
            continue;
        };
        let area = room::net_area(model, r, &shape);
        if r.fire_pvm.is_some() {
            out.concentrated = true;
        }
        let g = r.fire_group.trim();
        let ki = if g.is_empty() {
            out.no_group.push(id);
            None
        } else {
            let major = g.split('.').next().unwrap_or("");
            if heavy_list.iter().any(|h| h == major) {
                out.heavy = true;
            }
            groups.and_then(|t| fireparams::number(t.cell(g, "Ki")))
        };
        let ki = match ki {
            Some(k) => k,
            None => {
                out.k_assumed = true;
                k_default.unwrap_or(f64::NAN)
            }
        };
        ks += ki * area;
        s_all += area;
    }
    out.k = if s_all > 0.0 { ks / s_all } else { f64::NAN };
    // k1 (24) with the values of G.2 for solid matter
    let k1n = v("kp1n").zip(v("kp2n")).map(|(a, b)| a * b);
    let k1s = v("kp1s").zip(v("kp2s")).map(|(a, b)| a * b);
    out.k1 = match (k1n, k1s) {
        (Some(n), Some(s)) if z.pn + z.ps > 0.0 => (z.pn * n + z.ps * s) / (z.pn + z.ps),
        _ => f64::NAN,
    };
    // Sk (5.9.5): floors and ceilings, the bounding walls, less the
    // openings
    let floors: f64 = z
        .rooms
        .iter()
        .filter_map(|&id| {
            let ElementKind::Room(r) = &model.get(id)?.kind else {
                return None;
            };
            let s = room::shape(model, id)?;
            Some(room::net_area(model, r, &s))
        })
        .sum();
    out.sk = 2.0 * floors + bounding_walls(model, &z.rooms) - z.openings;
    out.k3 = if z.area > 0.0 {
        out.sk / z.area
    } else {
        f64::NAN
    };
    let (fo_min, fo_max) = (
        v("fo_min").unwrap_or(0.0),
        v("fo_max").unwrap_or(f64::INFINITY),
    );
    let fo_raw = if z.openings_root > 0.0 && out.sk > 0.0 {
        z.openings_root / out.sk
    } else {
        v("fo_closed").unwrap_or(f64::NAN)
    };
    out.fo = fo_raw.clamp(fo_min, fo_max);
    out.gamma = table(model, FIRE_GAMMA)
        .and_then(|t| line(&pairs(t), out.fo))
        .unwrap_or(f64::NAN);
    out.vv = out.gamma * out.fo * out.k3;
    out.tau = v("tau_share").unwrap_or(f64::NAN) * z.p * out.k1 / out.vv;
    out.f1 = (v("k4").unwrap_or(f64::NAN) * out.fo * out.k).clamp(fo_min, fo_max);
    out.te = if out.tau.is_finite() && out.f1.is_finite() && !out.concentrated {
        table(model, FIRE_EQUIV_TIME).and_then(|t| equiv_time(t, out.tau, out.f1))
    } else {
        None
    };
    // 5.2.3
    let system = model
        .project_info()
        .map(|p| p.1.fire_system.trim().to_string())
        .unwrap_or_default();
    out.no_risk = (system.is_empty() || system == "N")
        && !out.concentrated
        && out.no_group.is_empty()
        && !out.heavy
        && out
            .te
            .zip(v("no_risk_te"))
            .is_some_and(|(te, lim)| te <= lim + 1e-9);
    Some(out)
}

/// A production zone's grade by table 1 of STN 92 0201-2.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProdGrade {
    pub k5: f64,
    pub k6: f64,
    pub k8: f64,
    /// k8 was cut to its greatest value for a mixed or combustible
    /// structural system.
    pub k8_cut: bool,
    pub product: f64,
    /// The storeys of the building the row is chosen by.
    pub storeys: usize,
    pub grade: Option<u32>,
}

/// The grade from τe (table 1, 3.2.1).
pub fn grade(model: &Model, z: &ZoneRisk, p: &ProdRisk) -> Option<ProdGrade> {
    let te = p.te?;
    let t = table(model, FIRE_PRODUCTION);
    let v = |k: &str| value(t, k);
    let (above, below, _) = crate::firerisk::storeys(model);
    // (53) above ground: the storeys above ground; (54) under ground:
    // all the building's
    let npn = if z.underground { above + below } else { above }.max(1);
    let k5 = (npn as f64).sqrt();
    let system = model
        .project_info()
        .map(|p| p.1.fire_system.trim().to_string())
        .unwrap_or_default();
    let key = match system.to_lowercase().as_str() {
        "za" => "k6_Za",
        "zb" => "k6_Zb",
        "ha" => "k6_Ha",
        "hb" => "k6_Hb",
        _ => "k6_N",
    };
    let k6 = v(key)?;
    let mut k8 = k5 * k6 / v("k8_div")?;
    let mut k8_cut = false;
    if key != "k6_N" {
        if let Some(m) = v("k8_max") {
            if k8 > m {
                k8 = m;
                k8_cut = true;
            }
        }
    }
    let product = te * k8;
    let storeys = above + below;
    let low = v("storeys_low").unwrap_or(2.0);
    let g = table(model, FIRE_GRADE_PROD)?;
    let row = if (storeys as f64) <= low + 1e-9 {
        g.rows.first()
    } else {
        g.rows.get(1)
    }?;
    let mut grade = None;
    for (i, c) in row.iter().enumerate().skip(1).take(5) {
        let c = c.trim();
        if c == "-" || c.is_empty() {
            continue;
        }
        let fits = c.eq_ignore_ascii_case("nad")
            || fireparams::number(c).is_some_and(|lim| product <= lim + 1e-9);
        if fits {
            grade = Some(i as u32);
            break;
        }
    }
    Some(ProdGrade {
        k5,
        k6,
        k8,
        k8_cut,
        product,
        storeys,
        grade,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up values in the form of the norm's tables (the real ones
    /// are the designer's, never in the repository).
    const PARAMS: &str = "#table fire_equiv_time\n#columns t\t0,01\t0,1\n10\t10\t20\n20\t30\t50\n";

    /// Made-up tables in the form of the designer's files.
    const ZONE_PARAMS: &str = "#table fire_load\n#columns item\tname\tan\tpn\tnote\n\
        T1\tTest hall\t\t40\t\n\
        #table fire_fixed_load\n#columns area\twindows\tdoors\tfloors\n\
        1000\t2,0\t1,0\t4,0\n\t1,0\t0,5\t4,0\n\
        #table fire_opening_k\n#columns n\t10\t100\n\
        0,005\t0,01\t0,02\n0,1\t0,1\t0,2\n\
        #table fire_risk\n#columns key\tvalue\tnote\n\
        comm_pn\t5\t\nas\t0,9\t\nan_default\t1,0\t\nb_min\t0,5\t\nb_max\t2,0\t\n\
        n_min\t0,005\t\n\
        #table fire_grade\n#columns key\tvalue\tnote\ngrade\t0\t\n\
        #table fire_production\n#columns key\tvalue\tnote\n\
        kp1n\t0,9\t\nkp2n\t1\t\nkp1s\t0,8\t\nkp2s\t1\t\nk4\t1\t\nK_default\t1,5\t\n\
        fo_closed\t0,005\t\nfo_min\t0,005\t\nfo_max\t0,14\t\ntau_share\t0,8\t\n\
        no_risk_te\t5\t\nno_risk_groups\t6;7\t\nk6_N\t1\t\nk6_Hb\t2\t\n\
        k8_div\t2\t\nk8_max\t1,5\t\nstoreys_low\t2\t\n\
        #table fire_gamma\n#columns Fo\tgamma\n0,005\t8\n0,14\t4\n\
        #table fire_equiv_time\n#columns t\t0,005\t0,14\n5\t2\t6\n600\t40\t180\n\
        #table fire_groups\n#columns item\tname\tKi\tp1\tp2\n2.1\tTest\t0,6\t0,4\t0,09\n6.1\tHeavy\t1,8\t2,2\t0,1\n\
        #table fire_grade_prod\n#columns storeys\tg1\tg2\tg3\tg4\tg5\n2\t10\t20\t30\tnad\t-\n99\t5\t10\t20\t30\tnad\n";

    fn hall(group: &str, concentrated: bool) -> Model {
        use creabim_core::{Element, Transaction};
        let mut m = creabim_core::starter::starter_house();
        let rooms: Vec<Element> = m
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Room(_)))
            .cloned()
            .collect();
        let mut tx = Transaction::new("zones");
        for (i, e) in rooms.iter().enumerate() {
            let mut n = e.clone();
            if let ElementKind::Room(r) = &mut n.kind {
                r.fire_zone = "N1.01".into();
                r.fire_load = "T1".into();
                if i > 0 {
                    r.fire_group = group.into();
                }
                if concentrated && i == 0 {
                    r.fire_pvm = Some(50.0);
                }
            }
            tx = tx.replace(e.clone(), n);
        }
        tx.apply(&mut m).unwrap();
        let mut info = m.project_info().map(|p| p.1.clone()).unwrap_or_default();
        info.fire_params = fireparams::parse(ZONE_PARAMS);
        info.fire_system = "N".into();
        info.fire_setup.kind = Kind::Industrial;
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        m
    }

    /// The equivalent fire duration follows 5.6.5 step by step and the
    /// grade table 1 from τe·k8.
    #[test]
    fn a_production_zone_gets_its_equivalent_fire_duration_and_grade() {
        let m = hall("2.1", false);
        let z = &crate::firerisk::zones(&m)[0];
        let p = zone(&m, z).expect("a production building");
        assert!(p.missing.is_empty(), "{:?}", p.missing);
        // one room has no group: Ki of K_default
        assert!(p.k_assumed && p.no_group.len() == 1);
        assert!(p.k > 0.6 && p.k < 1.5);
        // Sk: floors, ceilings and walls, at least twice the floor
        assert!(p.sk > 2.0 * z.area, "{} {}", p.sk, z.area);
        assert!((p.k3 - p.sk / z.area).abs() < 1e-9);
        let k1 = (z.pn * 0.9 + z.ps * 0.8) / (z.pn + z.ps);
        assert!((p.k1 - k1).abs() < 1e-9);
        assert!(p.fo >= 0.005 && p.fo <= 0.14);
        let gamma = 8.0 + (4.0 - 8.0) * (p.fo - 0.005) / (0.14 - 0.005);
        assert!((p.gamma - gamma).abs() < 1e-9);
        assert!((p.vv - gamma * p.fo * p.k3).abs() < 1e-9);
        assert!((p.tau - 0.8 * z.p * k1 / p.vv).abs() < 1e-9);
        let f1 = (p.fo * p.k).clamp(0.005, 0.14);
        assert!((p.f1 - f1).abs() < 1e-12);
        let t = crate::firerisk::table(&m, FIRE_EQUIV_TIME).unwrap();
        assert_eq!(p.te, equiv_time(t, p.tau, f1));
        assert!(
            !p.no_risk,
            "a room without a group is never taken as without risk"
        );
        let g = grade(&m, z, &p).unwrap();
        assert!((g.k8 - g.k5 * 1.0 / 2.0).abs() < 1e-9);
        let want = match g.product {
            x if g.storeys <= 2 && x <= 10.0 => 1,
            x if g.storeys <= 2 && x <= 20.0 => 2,
            x if g.storeys <= 2 && x <= 30.0 => 3,
            _ if g.storeys <= 2 => 4,
            x if x <= 5.0 => 1,
            x if x <= 10.0 => 2,
            x if x <= 20.0 => 3,
            x if x <= 30.0 => 4,
            _ => 5,
        };
        assert_eq!(g.grade, Some(want));
        assert_eq!(crate::firegrade::zone_grade(&m, z).grade, Some(want));
    }

    /// A concentrated fire load is not worked out: no grade, and a
    /// group 6 or 7 never makes a zone without risk.
    #[test]
    fn a_concentrated_load_or_a_heavy_group_is_said() {
        let m = hall("2.1", true);
        let z = &crate::firerisk::zones(&m)[0];
        let p = zone(&m, z).unwrap();
        assert!(p.concentrated && p.te.is_none());
        let g = crate::firegrade::zone_grade(&m, z);
        assert_eq!(g.grade, None);
        assert!(g.missing.is_some_and(|s| s.contains("τem")));
        let m = hall("6.1", false);
        let z = &crate::firerisk::zones(&m)[0];
        assert!(zone(&m, z).unwrap().heavy);
    }

    #[test]
    fn table_f1_is_read_between_its_rows_and_columns() {
        let t = &fireparams::parse(PARAMS)[0];
        let at = |tau, f| equiv_time(t, tau, f).unwrap();
        assert!((at(10.0, 0.01) - 10.0).abs() < 1e-9);
        assert!((at(15.0, 0.01) - 20.0).abs() < 1e-9);
        assert!((at(15.0, 0.055) - 27.5).abs() < 1e-9);
        // under the first row the first row, over the last the last
        assert!((at(2.0, 0.1) - 20.0).abs() < 1e-9);
        assert!((at(99.0, 0.1) - 50.0).abs() < 1e-9);
    }
}
