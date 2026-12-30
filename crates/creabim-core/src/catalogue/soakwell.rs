//! A drilled soakaway well (vŕtaná vsakovacia studňa) as George's
//! schematic section draws it (2026-12-30, "Schématický rez vŕtanou
//! vsakovacou studňou"): a chamber of corrugated pipe D600 with its
//! telescopic pipe D600 and a cast iron cover A15 to D400 on the ground, a
//! gravel bottom, the storm drain D200 coming in 1000 under the ground
//! into a tee, over it the reducer 100/200 with a vent head, under it the
//! casing DN 200: solid, then perforated, then the sump (kalník).
//!
//! The section gives no depth and no borehole's diameter: they are the
//! hydrogeological survey's, so they are asked for and never proposed.
//! The chamber's heights it does not dimension are read off it by its
//! 1000 mm.

use super::site::{connection, ring};
use super::valvebox::rod;
use super::{cylinder, look, metal, squircle, v2, v3, Build, Look};
use crate::objects::{CatalogueObject, Mount, ObjectCategory};
use crate::Hatch;

/// The catalogue key's beginning; under the soakaways' own, so that the
/// networks, the reports and the classification take it for one.
pub const KEY: &str = "site-soakaway-well-";

/// The casing's and the inlet's nominal size, mm.
pub const CASING: u32 = 200;
/// The chamber's corrugated and telescopic pipe, m.
pub const CHAMBER: f64 = 0.6;
/// The chamber's gravel bottom under the inlet pipe's bottom, m.
pub const UNDER_INLET: f64 = 0.325;
/// The telescopic pipe's and the corrugated pipe's ends under the
/// ground, m.
pub const TELESCOPE_FOOT: f64 = 0.455;
pub const CORRUGATED_TOP: f64 = 0.225;
/// The cover's frame: across and high, m.
pub const FRAME: f64 = 0.8;
pub const FRAME_H: f64 = 0.085;
/// The vent head's top over the inlet pipe's bottom, m.
pub const VENT_OVER: f64 = 0.425;

/// The covers the section allows (STN EN 124).
pub const COVERS: [&str; 4] = ["A 15", "B 125", "C 250", "D 400"];

/// A drilled soakaway well, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Well {
    /// The borehole's bottom under the ground.
    pub depth: f64,
    /// The perforated casing's length.
    pub perforated: f64,
    /// The sump's under it.
    pub sump: f64,
    /// The borehole's diameter.
    pub bore: f64,
    /// The inlet pipe's bottom under the ground.
    pub inlet: f64,
    pub cover: &'static str,
}

impl Default for Well {
    /// What the section gives; the survey's values 0, still to enter.
    fn default() -> Self {
        Self {
            depth: 0.0,
            perforated: 0.0,
            sump: 0.0,
            bore: 0.0,
            inlet: 1.0,
            cover: COVERS[0],
        }
    }
}

impl Well {
    /// The chamber's bottom under the ground, m.
    pub fn chamber(&self) -> f64 {
        self.inlet + UNDER_INLET
    }

    /// The solid casing's length from the inlet pipe's bottom down, m.
    pub fn solid(&self) -> f64 {
        self.depth - self.inlet - self.perforated - self.sump
    }

    /// What is wrong with it or still missing, if anything.
    pub fn problem(&self) -> Option<&'static str> {
        if self.depth <= 0.0 || self.perforated <= 0.0 || self.bore <= 0.0 {
            return Some("Enter the borehole's depth and diameter and the perforated casing's length from the hydrogeological survey.");
        }
        if self.bore <= CASING as f64 / 1000.0 {
            return Some("The borehole has to be wider than the casing DN 200.");
        }
        if self.inlet < 0.5 {
            return Some("The inlet pipe has to lie at least 0,50 m deep: the vent head stands over it in the chamber.");
        }
        if self.sump < 0.0 || self.solid() < UNDER_INLET {
            return Some(
                "The perforated casing and the sump do not fit in the borehole under the chamber.",
            );
        }
        None
    }

    pub fn key(&self) -> String {
        let mm = |v: f64| (v * 1000.0).round() as i64;
        format!(
            "{KEY}{}-{}-{}-{}-{}-{}",
            mm(self.depth),
            mm(self.perforated),
            mm(self.sump),
            mm(self.bore),
            mm(self.inlet),
            COVERS.iter().position(|c| *c == self.cover).unwrap_or(0)
        )
    }

    /// "Drilled soakaway well DN 200, depth 10,0 m".
    pub fn name(&self) -> String {
        format!("Drilled soakaway well {}", self.size())
    }

    fn size(&self) -> String {
        format!("DN {CASING}, depth {} m", metres(self.depth))
    }
}

/// Metres to the decimetre, or finer where it needs it: "10,0", "8,25".
pub fn metres(v: f64) -> String {
    let s = format!("{v:.2}");
    s.strip_suffix('0').unwrap_or(&s).replace('.', ",")
}

/// Is `catalogue` (`starter/<key>`) a drilled soakaway well?
pub fn is_well(catalogue: &str) -> bool {
    catalogue.trim_start_matches("starter/").starts_with(KEY)
}

/// The well of a catalogue key.
pub fn of_key(catalogue: &str) -> Option<Well> {
    let rest = catalogue.trim_start_matches("starter/").strip_prefix(KEY)?;
    let n: Vec<f64> = rest
        .split('-')
        .map(|p| p.parse::<f64>().ok())
        .collect::<Option<_>>()?;
    let [depth, perforated, sump, bore, inlet, cover] = n[..] else {
        return None;
    };
    Some(Well {
        depth: depth / 1000.0,
        perforated: perforated / 1000.0,
        sump: sump / 1000.0,
        bore: bore / 1000.0,
        inlet: inlet / 1000.0,
        cover: COVERS.get(cover as usize)?,
    })
}

/// Its line in a site plan's legend.
pub fn legend(w: &Well, existing: bool) -> String {
    format!(
        "{} drilled soakaway well {}",
        if existing { "Existing" } else { "Proposed" },
        w.size()
    )
}

fn plastic(name: &str, rgb: [u8; 3]) -> Look {
    look(name, "plastic", Hatch::Empty, rgb, 0.6)
}

/// The well as a catalogue object, placed by its axis with its cover on
/// the ground.
pub fn well(w: &Well) -> CatalogueObject {
    let mut b = Build::new();
    let c = v2(0.0, 0.0);
    // heights over the borehole's bottom
    let z = |under: f64| w.depth - under;
    let r = CHAMBER / 2.0;
    let pipe = CASING as f64 / 2000.0;
    let pp = plastic("PP, corrugated pipe", [176, 92, 46]);
    let kg = plastic("PVC-U, storm drain", [196, 104, 48]);
    let casing = plastic("PVC-U, casing", [70, 110, 170]);
    let (sump, perforated) = (w.sump, w.sump + w.perforated);
    if sump > 0.0 {
        b.add(
            "Sump DN 200",
            casing.clone(),
            cylinder(c, pipe, 0.0, sump),
            false,
        );
    }
    b.add(
        "Perforated casing DN 200",
        plastic("PVC-U, perforated casing", [130, 170, 215]),
        cylinder(c, pipe, sump, perforated),
        false,
    );
    b.add(
        "Solid casing DN 200",
        casing,
        cylinder(c, pipe, perforated, z(w.inlet)),
        false,
    );
    b.add(
        "Tee DN 200",
        kg.clone(),
        cylinder(c, pipe + 0.01, z(w.inlet), z(w.inlet - 0.2)),
        false,
    );
    b.add(
        "Reducer 100/200",
        kg.clone(),
        cylinder(c, 0.055, z(w.inlet - 0.2), z(w.inlet - VENT_OVER + 0.04)),
        false,
    );
    b.add(
        "Vent head",
        plastic("Cap, black", [30, 30, 32]),
        cylinder(
            c,
            0.075,
            z(w.inlet - VENT_OVER + 0.04),
            z(w.inlet - VENT_OVER),
        ),
        false,
    );
    let gravel = look("Gravel", "stone", Hatch::Gravel, [200, 186, 150], 0.9);
    ring(
        &mut b,
        "Gravel bottom",
        &gravel,
        (c, pipe, r - 0.02),
        (z(w.chamber()), z(w.chamber()) + 0.05),
        24,
    );
    ring(
        &mut b,
        "Corrugated pipe D600",
        &pp,
        (c, r - 0.02, r),
        (z(w.chamber()), z(CORRUGATED_TOP)),
        24,
    );
    ring(
        &mut b,
        "Telescopic pipe D600",
        &plastic("PVC-U, telescopic pipe", [120, 120, 124]),
        (c, r - 0.04, r - 0.022),
        (z(TELESCOPE_FOOT), z(FRAME_H)),
        24,
    );
    b.add(
        &format!("Cast iron cover {}", w.cover),
        metal("Cast iron, cover", [50, 50, 54], 0.7),
        cylinder(c, FRAME / 2.0, z(FRAME_H), z(0.0)),
        false,
    );
    // the storm drain in, its bottom `inlet` deep
    let x = -r - 0.3;
    let axis = z(w.inlet) + pipe;
    b.add(
        "Storm drain in, DN 200",
        kg,
        rod(v3(x, 0.0, axis), v3(-pipe - 0.01, 0.0, axis), pipe),
        false,
    );
    connection(&mut b, "K", CASING, v3(x, 0.0, axis + pipe));
    // the plan: the cover, the casing, the drain in
    b.outline(squircle(c, r, r, 2.0, 40));
    b.outline(squircle(c, pipe, pipe, 2.0, 24));
    b.line(v2(x, 0.0), v2(-pipe, 0.0));
    b.at(-w.depth);
    b.finish(
        &w.key(),
        &w.name(),
        &format!(
            "Drilled rainwater soakaway well {} m deep, borehole {:.0} mm: chamber of corrugated pipe D600 with a telescopic pipe and a cast iron cover {}, gravel bottom, storm drain D200 in {:.0} mm under the ground, tee with a reducer 100/200 and a vent head; casing DN 200 solid, perforated {} m, sump {} m",
            metres(w.depth),
            w.bore * 1000.0,
            w.cover,
            w.inlet * 1000.0,
            metres(w.perforated),
            metres(w.sump)
        ),
        ObjectCategory::Site,
        ("IfcDistributionChamberElement", "SUMP"),
        Mount::Floor,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Well {
        Well {
            depth: 8.25,
            perforated: 4.0,
            sump: 1.0,
            bore: 0.3,
            ..Well::default()
        }
    }

    #[test]
    fn its_key_keeps_every_value_and_the_survey_s_are_asked_for() {
        let w = Well {
            cover: "D 400",
            ..some()
        };
        assert_eq!(of_key(&format!("starter/{}", w.key())), Some(w));
        assert_eq!(w.name(), "Drilled soakaway well DN 200, depth 8,25 m");
        assert_eq!(metres(10.0), "10,0");
        assert!(w.problem().is_none());
        assert!(Well::default().problem().is_some());
        for bad in [
            Well { bore: 0.2, ..w },
            Well {
                perforated: 7.0,
                ..w
            },
            Well { inlet: 0.3, ..w },
        ] {
            assert!(bad.problem().is_some(), "{bad:?}");
        }
    }

    #[test]
    fn it_stands_with_its_cover_on_the_ground_and_its_drain_1000_deep() {
        let o = well(&some()).object;
        let (lo, hi) = o.bounds();
        assert!((o.offset + 8.25).abs() < 1e-9);
        assert!(lo.z.abs() < 1e-9 && (hi.z - 8.25).abs() < 1e-9, "{lo} {hi}");
        let drain = o
            .parts
            .iter()
            .find(|p| p.name.starts_with("Storm drain"))
            .unwrap();
        let low = drain
            .mesh
            .vertices
            .iter()
            .map(|v| v.z)
            .fold(f64::MAX, f64::min);
        assert!((low - 7.25).abs() < 0.01, "{low}");
    }
}
