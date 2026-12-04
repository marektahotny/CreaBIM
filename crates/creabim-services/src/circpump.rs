//! The hot water circulation pump: real makers' pumps for drinking hot
//! water (George 2026-12-04), chosen for the duty point the circulation
//! calculation finds (Qc, and the head of its critical loop), and put on
//! the circulation (C) where it comes back to the heater.
//!
//! The data are the makers' own, as printed:
//! - Grundfos COMFORT PM: data booklet 98553150 05.2020 (type key, the
//!   product numbers, L1/H3/B1/B2, weights), Grundfos Product Center
//!   sheets 99164484 and 99164488 (7 W, 10 bar, 2–95 °C), and the
//!   brochure „COMFORT PM“ (pumpa.eu 03_CS_MAS00468: Qmax 0,7 m³/h,
//!   Hmax 1,2 m; the sheets print 14 dm, the lower is taken).
//! - Wilo Star-Z NOVA A and T: Wilo data sheet 18. 7. 2025 (pumpa.eu
//!   03_CS_tech-list_1) and wilo.com 4132761: Qmax 0,4 m³/h, H 1,0 m,
//!   L0 138 mm, G 1, 3–5 W (T 5–7 W), 10 bar.
//!
//! The makers print their Q-H curves only as pictures, so a pump's curve
//! here is the straight line from its highest head to its largest flow,
//! which a circulator's curve stays over (it is convex up): the head
//! read off it is never more than the pump gives.

/// A circulation pump for drinking hot water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircPump {
    /// Its id in files ("GF-COMFORT-15-14-BXPM").
    pub id: &'static str,
    pub maker: &'static str,
    pub name: &'static str,
    /// The maker's product number.
    pub article: &'static str,
    /// The highest head, m, at no flow.
    pub h_max_m: f64,
    /// The largest flow, m³/h, at no head.
    pub q_max_m3h: f64,
    /// Power input, W: least and most.
    pub p1_w: (f64, f64),
    /// Its connection ("Rp 1/2", "G 1").
    pub connection: &'static str,
    /// From port to port, mm.
    pub port_mm: f64,
    /// Its motor: how far it stands off the pipe, its width and its
    /// depth, mm.
    pub motor_mm: (f64, f64, f64),
    pub weight_kg: f64,
    /// A shut-off ball valve and a check valve in its body.
    pub valves: bool,
    /// What else it has: AUTOADAPT, a timer, a thermostat.
    pub about: &'static str,
}

impl CircPump {
    /// Its name as drawings and take-offs give it.
    pub fn full_name(&self) -> String {
        format!("{} {}", self.maker, self.name)
    }

    /// The head it gives at `q_m3h`, m: on the straight line under its
    /// curve; none past its largest flow.
    pub fn head_at(&self, q_m3h: f64) -> Option<f64> {
        (q_m3h <= self.q_max_m3h).then(|| self.h_max_m * (1.0 - q_m3h / self.q_max_m3h))
    }

    /// It carries `q_m3h` against `h_m`.
    pub fn fits(&self, q_m3h: f64, h_m: f64) -> bool {
        self.head_at(q_m3h).is_some_and(|h| h + 1e-9 >= h_m)
    }
}

#[allow(clippy::too_many_arguments)]
const fn gf(
    id: &'static str,
    name: &'static str,
    article: &'static str,
    connection: &'static str,
    port_mm: f64,
    h3: f64,
    weight_kg: f64,
    valves: bool,
    about: &'static str,
) -> CircPump {
    CircPump {
        id,
        maker: "Grundfos",
        name,
        article,
        h_max_m: 1.2,
        q_max_m3h: 0.7,
        p1_w: (7.0, 7.0),
        connection,
        port_mm,
        motor_mm: (h3, 84.0, 79.5),
        weight_kg,
        valves,
        about,
    }
}

/// The pumps, the one first that the calculation takes when it fits:
/// those with their own shut-off and check valve, the least power first.
pub const PUMPS: &[CircPump] = &[
    CircPump {
        id: "WILO-STARZ-NOVA-A",
        maker: "Wilo",
        name: "Star-Z NOVA A",
        article: "4132761",
        h_max_m: 1.0,
        q_max_m3h: 0.4,
        p1_w: (3.0, 5.0),
        connection: "G 1",
        port_mm: 138.0,
        motor_mm: (119.0, 83.0, 84.0),
        weight_kg: 1.0,
        valves: true,
        about: "guľový uzáver a spätná klapka v telese",
    },
    gf(
        "GF-COMFORT-15-14-BXPM",
        "COMFORT 15-14 BX PM",
        "97916772",
        "G 1",
        140.0,
        119.0,
        1.35,
        true,
        "uzatvárací ventil a spätná klapka v telese",
    ),
    gf(
        "GF-COMFORT-15-14-BXAPM",
        "COMFORT 15-14 BXA PM",
        "97916749",
        "G 1",
        140.0,
        129.0,
        1.35,
        true,
        "AUTOADAPT (snímač na výstupe TV); nie s termostatickými cirkulačnými ventilmi",
    ),
    gf(
        "GF-COMFORT-15-14-BXDTPM",
        "COMFORT 15-14 BXDT PM",
        "99831281",
        "G 1",
        140.0,
        124.0,
        1.2,
        true,
        "digitálne časové spínanie",
    ),
    CircPump {
        id: "WILO-STARZ-NOVA-T",
        maker: "Wilo",
        name: "Star-Z NOVA T",
        article: "4222650",
        h_max_m: 1.0,
        q_max_m3h: 0.4,
        p1_w: (5.0, 7.0),
        connection: "G 1",
        port_mm: 138.0,
        motor_mm: (119.0, 83.0, 84.0),
        weight_kg: 1.2,
        valves: true,
        about: "časový spínač, regulácia teploty, termická dezinfekcia",
    },
    gf(
        "GF-COMFORT-15-14-BPM",
        "COMFORT 15-14 B PM",
        "97916771",
        "Rp 1/2",
        80.0,
        119.0,
        1.0,
        false,
        "bez ventilov: uzáver a spätná klapka zvlášť",
    ),
    gf(
        "GF-COMFORT-15-14-BAPM",
        "COMFORT 15-14 BA PM",
        "97916757",
        "Rp 1/2",
        80.0,
        129.0,
        1.0,
        false,
        "AUTOADAPT; bez ventilov",
    ),
    gf(
        "GF-COMFORT-15-14-BDTPM",
        "COMFORT 15-14 BDT PM",
        "99812350",
        "Rp 1/2",
        80.0,
        124.0,
        1.0,
        false,
        "digitálne časové spínanie; bez ventilov",
    ),
];

pub fn by_id(id: &str) -> Option<&'static CircPump> {
    PUMPS.iter().find(|p| p.id == id)
}

/// The first pump that carries `q_m3h` against `h_m`.
pub fn select(q_m3h: f64, h_m: f64) -> Option<&'static CircPump> {
    PUMPS.iter().find(|p| p.fits(q_m3h, h_m))
}

/// Where the pump goes: on the circulation's first flat stretch from the
/// heater (the tree's root), `at` m from its start (clamped into it).
/// Its pipe, the place along it (0 its start, 1 its end) and whether the
/// water runs from the pipe's end to its start.
pub fn place(model: &creabim_core::Model) -> Option<(creabim_core::ElementId, f64, bool)> {
    use creabim_core::fixture::ConnKind;
    let ci = crate::tree::build_objects(model, "C", ConnKind::C, true)?;
    let kids = ci.children();
    let mut i = 0;
    // past risers, to the first flat piece the pump fits on (a riser
    // is a point in plan): by the heater, before the circulation drops
    // into the floor
    for _ in 0..8 {
        let s = ci.stretches.get(i)?;
        if !s.is_vertical() && s.length() > 0.12 {
            break;
        }
        match kids[i].first() {
            Some(&k) => i = k,
            None => break,
        }
    }
    let s = ci.stretches.get(i)?;
    let len = s.length();
    let d = 0.3_f64.min(len * 0.5);
    let at = s.a + (s.b - s.a).normalize_or_zero() * d;
    let p = &s.pipe;
    let z = glam::DVec3::Z * model.level(p.level).map_or(0.0, |l| l.elevation);
    let (a, b) = (p.start + z, p.end + z);
    let ab = b - a;
    let t = ((at - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
    // the circulation runs back to the heater: from b to a of the stretch
    let back = (s.a - s.b).dot(ab) < 0.0;
    Some((s.id, t, back))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_first_that_fits() {
        // George's house: 29,5 l/h against 10,5 kPa ≈ 1,07 m
        let p = select(0.0295, 1.07).unwrap();
        assert_eq!(p.id, "GF-COMFORT-15-14-BXPM");
        // Wilo's line gives 0,93 m there
        assert!(!by_id("WILO-STARZ-NOVA-A").unwrap().fits(0.0295, 1.07));
        assert_eq!(select(0.03, 0.5).unwrap().id, "WILO-STARZ-NOVA-A");
        assert!(select(0.03, 2.0).is_none());
        assert!(by_id("GF-COMFORT-15-14-BPM")
            .unwrap()
            .head_at(0.8)
            .is_none());
    }
}
