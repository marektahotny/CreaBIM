//! The evacuation along the model's unprotected escape routes (PBS
//! check, George 2026-12-06 "skús tie kontroly zaviesť aj do appky"):
//! from each storey to the way out of the building, its length, the
//! persons, the narrowest place and the time the evacuation takes
//! against the time allowed.
//!
//! tu = k · lu / vu + E · s / (Ku · u) (STN 92 0201-3, 9.1, rovnica (1);
//! k = 1,00 where all persons pass the whole route, as with a single
//! one, 10.10), against the allowed time of decree 94/2004 Z. z.
//! annex 8. The speeds and capacities are the decree's annex 12; the
//! lower values of the norm's table 6, the conditions coefficient s
//! (table 7) and the limits of a single route (table 3) are read from
//! the designer's parameter tables (`escape_speed`, `escape_s`,
//! `escape`), never written here.

use creabim_core::fireparams;
use creabim_core::firesetup::{FireSetup, Mobility};
use creabim_core::{ElementId, ElementKind, Model};

/// Table 6 of STN 92 0201-3: rows `flat`, `down`, `up`; columns `vu`,
/// `ku` and the lower `vu_reduced`, `ku_reduced`.
pub const ESCAPE_SPEED: &str = "escape_speed";
/// Table 7 of STN 92 0201-3: rows `able`, `limited`, `unable`; column
/// `nuc` (an unprotected route, simultaneous evacuation).
pub const ESCAPE_S: &str = "escape_s";
/// Single values of STN 92 0201-3 (key, value): `crowded` (m² a person
/// under which the lower speeds hold, 9.2), `min_es` (9.3.2), `single_above`,
/// `single_below` (table 3 item 3 a)), `single_few` (table 3 note 2),
/// `limited_width` (11.6).
pub const ESCAPE: &str = "escape";

/// The tables, in the order the parameter window lists them.
pub const TABLES: [&str; 3] = [ESCAPE_SPEED, ESCAPE_S, ESCAPE];

/// The decree's annex 12: speed m/min and capacity persons/min, on the
/// flat, down stairs, up stairs.
pub const DECREE_SPEED: [(f64, f64); 3] = [(30.0, 40.0), (25.0, 30.0), (20.0, 25.0)];

/// Which way a route goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Flat,
    Down,
    Up,
}

impl Way {
    fn key(self) -> &'static str {
        match self {
            Way::Flat => "flat",
            Way::Down => "down",
            Way::Up => "up",
        }
    }

    fn index(self) -> usize {
        match self {
            Way::Flat => 0,
            Way::Down => 1,
            Way::Up => 2,
        }
    }
}

/// A stair on a route: its plan length along the walking line, its
/// slope, degrees, and its width, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StairPart {
    pub stair: ElementId,
    pub length: f64,
    pub slope: f64,
    pub width: f64,
}

/// The evacuation from one storey.
#[derive(Clone, Debug, PartialEq)]
pub struct Evacuation {
    /// The storey the route starts on and the one it leaves by.
    pub level: ElementId,
    pub exit_level: ElementId,
    /// lu, m: on the storey, on the stairs, on the exit storey.
    pub length: f64,
    pub stairs: Vec<StairPart>,
    /// The persons E of every storey that leaves by the same way.
    pub persons: u32,
    /// The rooms' floor area those persons have, m².
    pub area: f64,
    pub way: Way,
    /// A single escape route (one way out of the building, or one stair).
    pub single: bool,
    /// The narrowest place: a door or a stair, its width, m.
    pub narrowest: Option<(ElementId, f64)>,
    /// The coefficient of combustibles of the zones it passes, the
    /// greatest; none where no zone has one.
    pub a: Option<f64>,
}

impl Evacuation {
    /// The escape lanes u the narrowest place counts for: multiples of
    /// half a lane of 0,55 m (vyhl. 94/2004 § 68 ods. 2, 4), a door of
    /// 0,80 m one and a half (§ 68 ods. 3).
    pub fn lanes(&self) -> f64 {
        self.narrowest.map_or(0.0, |(_, w)| lanes(w))
    }

    /// Whether the lower speeds of table 6 hold: persons with a limited
    /// ability to move or unable to, or less than `crowded` m² a person.
    pub fn reduced(&self, mobility: Mobility, crowded: Option<f64>) -> bool {
        mobility != Mobility::Able
            || crowded.is_some_and(|c| self.persons > 0 && self.area / (self.persons as f64) < c)
    }
}

/// The lanes a width counts for.
pub fn lanes(width: f64) -> f64 {
    let halves = ((width / 0.55) * 2.0 + 1e-6).floor() / 2.0;
    if width >= 0.8 - 1e-6 {
        halves.max(1.5)
    } else {
        halves
    }
}

/// The figures of one evacuation, or what is missing to work them out.
#[derive(Clone, Debug, PartialEq)]
pub struct Time {
    pub vu: f64,
    pub ku: f64,
    pub s: f64,
    /// E · s as counted (at least `min_es`).
    pub es: f64,
    /// 1,00 for a single route, else 0,75.
    pub k: f64,
    pub u: f64,
    pub tu: f64,
    pub tud: f64,
    pub reduced: bool,
}

/// A value of the table `id`: its row `key`, column `column`.
fn cell(model: &Model, id: &str, key: &str, column: &str) -> Option<f64> {
    let t = crate::firerisk::table(model, id)?;
    fireparams::number(t.cell(key, column))
}

/// A single value of [`ESCAPE`].
pub fn value(model: &Model, key: &str) -> Option<f64> {
    cell(model, ESCAPE, key, "value")
}

/// tu and tud of `e`, or the table or value that is missing.
pub fn time(model: &Model, setup: &FireSetup, e: &Evacuation) -> Result<Time, String> {
    let crowded = value(model, "crowded");
    let reduced = e.reduced(setup.mobility, crowded);
    let (vu, ku) = if reduced {
        match (
            cell(model, ESCAPE_SPEED, e.way.key(), "vu_reduced"),
            cell(model, ESCAPE_SPEED, e.way.key(), "ku_reduced"),
        ) {
            (Some(v), Some(k)) => (v, k),
            _ => return Err(format!("{ESCAPE_SPEED} (STN 92 0201-3, tab. 6)")),
        }
    } else {
        DECREE_SPEED[e.way.index()]
    };
    // § 66 (3), (4): stairs steeper than 35°
    let steep = e
        .stairs
        .iter()
        .map(|s| s.slope - 35.0)
        .fold(0.0, f64::max)
        .ceil();
    let (vu, ku) = (vu - steep, ku - 1.5 * steep);
    let s = cell(model, ESCAPE_S, setup.mobility.key(), "nuc")
        .ok_or_else(|| format!("{ESCAPE_S} (STN 92 0201-3, tab. 7)"))?;
    let min_es =
        value(model, "min_es").ok_or_else(|| format!("{ESCAPE} min_es (STN 92 0201-3, 9.3.2)"))?;
    let es = (e.persons as f64 * s).max(min_es);
    let a = e.a.ok_or_else(|| "a".to_string())?;
    let tud = creabim_services::evacuation::allowed_time(
        creabim_services::evacuation::Route::UnprotectedA(a),
        e.single,
    )
    .ok_or_else(|| "tud".to_string())?;
    let u = e.lanes();
    if u <= 0.0 || vu <= 0.0 || ku <= 0.0 {
        return Err("u".into());
    }
    let k = if e.single { 1.0 } else { 0.75 };
    let tu = k * e.length / vu + es / (ku * u);
    Ok(Time {
        vu,
        ku,
        s,
        es,
        k,
        u,
        tu,
        tud,
        reduced,
    })
}

/// STN 73 0802's own escape tables (a change of a building by it):
/// tab. 18 lengths, tab. 19 K, tab. 21 s and the single values of
/// chapter 8.
pub const ESCAPE_LENGTH_0802: &str = "escape_length_0802";
pub const ESCAPE_K_0802: &str = "escape_k_0802";
pub const ESCAPE_S_0802: &str = "escape_s_0802";
pub const ESCAPE_0802: &str = "escape_0802";
pub const TABLES_0802: [&str; 4] = [
    ESCAPE_LENGTH_0802,
    ESCAPE_K_0802,
    ESCAPE_S_0802,
    ESCAPE_0802,
];

/// An unprotected escape route by STN 73 0802 chapter 8.
#[derive(Clone, Debug, PartialEq)]
pub struct Nuc0802 {
    pub a: f64,
    pub under: bool,
    /// Tab. 18: the greatest length, m.
    pub length_max: f64,
    /// Tab. 19 K and tab. 21 s, u = E·s/K (19); `k` none where tab. 19
    /// allows no single route (a over 1,1).
    pub k: Option<f64>,
    pub s: f64,
    pub u_need: f64,
    pub u_have: f64,
    /// Tab. 17 item 3 a): the persons a single route takes, and whether
    /// a lets it (a <= 1,1 or E <= 10, note d)).
    pub single_max: Option<f64>,
    pub single_a_ok: bool,
}

/// A single value of [`ESCAPE_0802`].
pub fn value_0802(model: &Model, key: &str) -> Option<f64> {
    cell(model, ESCAPE_0802, key, "value")
}

/// A row read between the columns its header names by numbers (a):
/// `None` where the cell met is "-".
fn by_a(t: &fireparams::ParamTable, row: &[String], a: f64) -> Option<Option<f64>> {
    let mut pts: Vec<(f64, Option<f64>)> = t
        .columns
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, c)| Some((fireparams::number(c)?, fireparams::number(row.get(i)?))))
        .collect();
    pts.sort_by(|x, y| x.0.total_cmp(&y.0));
    let first = pts.first()?;
    if a <= first.0 {
        return Some(first.1);
    }
    for w in pts.windows(2) {
        if a <= w[1].0 + 1e-9 {
            return Some(match (w[0].1, w[1].1) {
                (Some(x), Some(y)) => {
                    let f = (a - w[0].0) / (w[1].0 - w[0].0);
                    Some(x + (y - x) * f)
                }
                // "-" on either side: none, but the exact column itself
                (Some(x), None) if (a - w[0].0).abs() < 1e-9 => Some(x),
                (None, Some(y)) if (a - w[1].0).abs() < 1e-9 => Some(y),
                _ => None,
            });
        }
    }
    Some(pts.last()?.1)
}

/// Tab. 18 of STN 73 0802: the length limit at `a`.
fn length_0802(model: &Model, a: f64, single: bool, under: bool) -> Option<f64> {
    let t = crate::firerisk::table(model, ESCAPE_LENGTH_0802)?;
    let col = t.column(match (single, under) {
        (true, false) => "single",
        (true, true) => "single_under",
        (false, false) => "multi",
        (false, true) => "multi_under",
    })?;
    let mut rows: Vec<(f64, f64)> = t
        .rows
        .iter()
        .filter_map(|r| {
            Some((
                fireparams::number(r.first()?)?,
                fireparams::number(r.get(col)?)?,
            ))
        })
        .collect();
    rows.sort_by(|x, y| x.0.total_cmp(&y.0));
    let first = rows.first()?;
    if a <= first.0 {
        return Some(first.1);
    }
    for w in rows.windows(2) {
        if a <= w[1].0 + 1e-9 {
            let f = (a - w[0].0) / (w[1].0 - w[0].0);
            return Some(w[0].1 + (w[1].1 - w[0].1) * f);
        }
    }
    rows.last().map(|r| r.1)
}

/// The figures of STN 73 0802 chapter 8 for `e`, or the table or value
/// that is missing ("a", "u" as in [`time`]).
pub fn nuc_0802(
    model: &Model,
    setup: &FireSetup,
    e: &Evacuation,
    under: bool,
) -> Result<Nuc0802, String> {
    let a = e.a.ok_or_else(|| "a".to_string())?;
    let length_max = length_0802(model, a, e.single, under)
        .ok_or_else(|| format!("{ESCAPE_LENGTH_0802} (STN 73 0802, tab. 18)"))?;
    let kt = crate::firerisk::table(model, ESCAPE_K_0802)
        .ok_or_else(|| format!("{ESCAPE_K_0802} (STN 73 0802, tab. 19)"))?;
    let key = format!(
        "{}_{}",
        if e.single { "single" } else { "multi" },
        e.way.key()
    );
    let row = kt
        .rows
        .iter()
        .find(|r| r.first().is_some_and(|k| k.trim() == key))
        .ok_or_else(|| format!("{ESCAPE_K_0802} {key} (STN 73 0802, tab. 19)"))?;
    let k = by_a(kt, row, a).ok_or_else(|| format!("{ESCAPE_K_0802} (STN 73 0802, tab. 19)"))?;
    let s = cell(model, ESCAPE_S_0802, setup.mobility.key(), "nuc")
        .ok_or_else(|| format!("{ESCAPE_S_0802} (STN 73 0802, tab. 21)"))?;
    let v =
        |k: &str| value_0802(model, k).ok_or_else(|| format!("{ESCAPE_0802} {k} (STN 73 0802, 8)"));
    let few = v("single_few")?;
    let u_have = e.lanes();
    if u_have <= 0.0 {
        return Err("u".into());
    }
    let persons = e.persons as f64;
    let u_need = match k {
        Some(k) if k > 0.0 => persons * s / k,
        // a single route at a over 1,1 (tab. 19 note a)): 1,5 lanes
        _ => v("single_min_lanes")?,
    };
    let (single_max, single_a_ok) = if e.single {
        let max = v(if under {
            "single_nuc_below"
        } else {
            "single_nuc_above"
        })?;
        (
            Some(max),
            a <= v("single_a")? + 1e-9 || persons <= few + 1e-9,
        )
    } else {
        (None, true)
    };
    Ok(Nuc0802 {
        a,
        under,
        length_max,
        k,
        s,
        u_need,
        u_have,
        single_max,
        single_a_ok,
    })
}

/// A stair's part of a route.
fn stair_part(model: &Model, id: ElementId, s: &creabim_core::Stair) -> StairPart {
    let lay = s.layout(s.rise(model));
    let run: f64 = lay.flights.iter().map(|f| f.run(s.tread)).sum();
    let deep = match s.ramp_plan {
        Some(p) if s.ramp.is_some() && p.shape != creabim_core::ramp::RampShape::L => p.landing,
        _ => s.width,
    };
    let landing = lay.landings.len() as f64 * deep;
    let slope = if s.ramp.is_some() || s.tread <= 0.0 {
        0.0
    } else {
        (lay.riser / s.tread).atan().to_degrees()
    };
    StairPart {
        stair: id,
        length: run + landing,
        slope,
        width: s.width,
    }
}

/// The evacuations of the model: one from every storey with rooms that
/// has an escape route. A storey with no way out of the building leaves
/// by the stairs to the nearest storey that has one, below it above
/// ground, above it under ground; its persons are counted with that
/// storey's.
pub fn evacuations(model: &Model) -> Vec<Evacuation> {
    let sorted: Vec<ElementId> = creabim_core::levels::sorted(model)
        .into_iter()
        .map(|l| l.0)
        .filter(|l| {
            model
                .iter()
                .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.level == *l))
        })
        .collect();
    if sorted.is_empty() {
        return vec![];
    }
    let first = crate::firezones::fire_height(model).map(|h| h.first);
    let first_at = first
        .and_then(|f| sorted.iter().position(|l| *l == f))
        .unwrap_or(0);
    // above the entrance storey a door to the open air is one to a
    // balcony or a terrace, not to the ground: those storeys leave by
    // their stairs
    let routes: Vec<crate::fireplan::Routes> = sorted
        .iter()
        .enumerate()
        .map(|(i, l)| {
            if i > first_at {
                crate::fireplan::routes_to_stairs(model, *l)
            } else {
                crate::fireplan::routes(model, *l)
            }
        })
        .collect();
    // each storey's way out: its own, or the nearest one with exits
    // towards the ground
    let exit_of = |i: usize| -> Option<usize> {
        if !routes[i].to_stairs {
            return Some(i);
        }
        if i >= first_at {
            (0..i).rev().find(|&j| !routes[j].to_stairs)
        } else {
            (i + 1..sorted.len()).find(|&j| !routes[j].to_stairs)
        }
    };
    // persons and area by storey
    let mut persons = vec![0u32; sorted.len()];
    let mut area = vec![0.0f64; sorted.len()];
    for r in crate::occupancy::rooms(model) {
        let level = match model.get(r.room).map(|e| &e.kind) {
            Some(ElementKind::Room(room)) => room.level,
            _ => continue,
        };
        if let Some(i) = sorted.iter().position(|l| *l == level) {
            persons[i] += r.persons.unwrap_or(0);
            area[i] += r.area;
        }
    }
    // a of each storey's zones
    let risks = crate::firerisk::zones(model);
    let a_of = |i: usize| -> Option<f64> {
        let mut a: Option<f64> = None;
        for e in model.iter() {
            if let ElementKind::Room(r) = &e.kind {
                if r.level != sorted[i] {
                    continue;
                }
                if let Some(z) = risks.iter().find(|z| z.code == r.fire_zone.trim()) {
                    a = Some(a.map_or(z.a, |x: f64| x.max(z.a)));
                }
            }
        }
        a
    };
    let stairs: Vec<(ElementId, creabim_core::Stair)> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Stair(s) => Some((e.id, s.clone())),
            _ => None,
        })
        .collect();
    let door_width =
        |rt: &crate::fireplan::Routes| rt.doors.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1));
    let mut out = vec![];
    for i in 0..sorted.len() {
        let Some(x) = exit_of(i) else { continue };
        let (Some(own), Some(at_exit)) = (routes[i].longest, routes[x].longest) else {
            continue;
        };
        // the storeys leaving by x
        let group: Vec<usize> = (0..sorted.len())
            .filter(|&j| exit_of(j) == Some(x))
            .collect();
        let e_sum: u32 = group.iter().map(|&j| persons[j]).sum();
        let area_sum: f64 = group.iter().map(|&j| area[j]).sum();
        // the stairs between i and x: those starting on the lower storeys
        let (lo, hi) = (i.min(x), i.max(x));
        let mut parts = vec![];
        let mut one_stair = false;
        for level in &sorted[lo..hi] {
            let here: Vec<&(ElementId, creabim_core::Stair)> =
                stairs.iter().filter(|s| s.1.level == *level).collect();
            if here.len() == 1 {
                one_stair = true;
            }
            if let Some(s) = here
                .iter()
                .map(|s| stair_part(model, s.0, &s.1))
                .min_by(|a, b| a.length.total_cmp(&b.length))
            {
                parts.push(s);
            }
        }
        let length = if i == x {
            own
        } else {
            own + parts.iter().map(|p| p.length).sum::<f64>() + at_exit
        };
        let way = match i.cmp(&x) {
            std::cmp::Ordering::Equal => Way::Flat,
            std::cmp::Ordering::Greater => Way::Down,
            std::cmp::Ordering::Less => Way::Up,
        };
        let mut narrow: Vec<(ElementId, f64)> = vec![];
        narrow.extend(door_width(&routes[i]));
        narrow.extend(door_width(&routes[x]));
        narrow.extend(parts.iter().map(|p| (p.stair, p.width)));
        let narrowest = narrow.into_iter().min_by(|a, b| a.1.total_cmp(&b.1));
        let a = (lo..=hi).filter_map(a_of).reduce(f64::max);
        out.push(Evacuation {
            level: sorted[i],
            exit_level: sorted[x],
            length,
            stairs: parts,
            persons: e_sum,
            area: area_sum,
            way,
            single: routes[x].exits.len() < 2 || (i != x && one_stair),
            narrowest,
            a,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_door_of_80_counts_one_and_a_half_lanes() {
        assert_eq!(lanes(0.55), 1.0);
        assert_eq!(lanes(0.7), 1.0);
        assert_eq!(lanes(0.8), 1.5);
        assert_eq!(lanes(0.9), 1.5);
        assert_eq!(lanes(1.1), 2.0);
        assert_eq!(lanes(1.65), 3.0);
    }

    #[test]
    fn the_starter_house_has_a_way_out_of_each_storey() {
        let m = creabim_core::starter::starter_house();
        let ev = evacuations(&m);
        assert!(!ev.is_empty());
        for e in &ev {
            assert!(e.length > 0.0, "{e:?}");
            if e.level != e.exit_level {
                assert!(!e.stairs.is_empty(), "{e:?}");
                assert_eq!(e.way, Way::Down);
            }
        }
    }

    /// STN 73 0802 chapter 8 in made-up tables of its shape: the length,
    /// K read between the columns of a, the lanes and a single route.
    #[test]
    fn a_route_of_a_change_by_0802_takes_its_tables() {
        let tables =
            "#table escape_length_0802\n#columns a\tsingle\tsingle_under\tmulti\tmulti_under\n\
            0,5\t40\t30\t80\t40\n1,0\t20\t20\t40\t40\n\
            #table escape_k_0802\n#columns key\t1,3\t1,1\t1,0\t0,5\n\
            single_flat\t-\t40\t60\t100\nmulti_flat\t50\t80\t100\t150\n\
            #table escape_s_0802\n#columns key\tnuc\nable\t1,0\nlimited\t2,0\n\
            #table escape_0802\n#columns key\tvalue\tnote\n\
            single_nuc_above\t100\t\nsingle_nuc_below\t20\t\nsingle_a\t1,1\t\n\
            single_few\t10\t\nsingle_min_lanes\t1,5\t\n";
        let mut m = Model::default();
        let info = creabim_core::ProjectInfo {
            fire_params: fireparams::parse(tables),
            ..Default::default()
        };
        creabim_core::set_project(&m, info).apply(&mut m).unwrap();
        let mut e = Evacuation {
            level: ElementId::new(),
            exit_level: ElementId::new(),
            length: 10.0,
            stairs: vec![],
            persons: 30,
            area: 100.0,
            way: Way::Flat,
            single: true,
            narrowest: Some((ElementId::new(), 0.8)),
            a: Some(0.75),
        };
        let setup = FireSetup::default();
        let n = nuc_0802(&m, &setup, &e, false).unwrap();
        assert!((n.length_max - 30.0).abs() < 1e-9);
        assert!((n.k.unwrap() - 80.0).abs() < 1e-9);
        assert!((n.u_need - 30.0 / 80.0).abs() < 1e-9);
        assert_eq!(n.u_have, 1.5);
        assert_eq!(n.single_max, Some(100.0));
        assert!(n.single_a_ok);
        // under ground
        assert_eq!(
            nuc_0802(&m, &setup, &e, true).unwrap().single_max,
            Some(20.0)
        );
        // a over 1,1 with a single route: no K, 1,5 lanes, more than 10
        // persons not allowed
        e.a = Some(1.2);
        let n = nuc_0802(&m, &setup, &e, false).unwrap();
        assert_eq!(n.k, None);
        assert_eq!(n.u_need, 1.5);
        assert!(!n.single_a_ok);
        // more routes: K between the columns 1,1 and 1,3
        e.single = false;
        let n = nuc_0802(&m, &setup, &e, false).unwrap();
        assert!((n.k.unwrap() - 65.0).abs() < 1e-9);
        assert_eq!(n.single_max, None);
    }
}
