//! A split heat pump's refrigerant set between its outdoor and indoor
//! unit, drawn as one run of the system "CH" (George 2026-11-29): what
//! one metre of it is made of, for the take-off. The copper tubes are
//! Wieland's cuprofrio (Cu-DHP, soft, in 50 m coils, STN EN 12735-1) as
//! the catalogue "Plumbing, Heating, ACR and Medical Copper Tubes"
//! (Wieland-Werke, 2026) prints them; the insulation and the cable are
//! what Midea's "M-thermal Split Outdoor Unit Installation and Owner's
//! Manual" (MHA-V4…10W/D2N8) asks for (7.3 and 9.1). Nothing here is
//! worked out or guessed.

use creabim_core::mep::{refrigerant_insulation_mm, Pipe};

/// One ACR copper tube of the catalogue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tube {
    /// Inches, as sold.
    pub inch: &'static str,
    /// Outside diameter and wall, mm.
    pub d: f64,
    pub wall: f64,
    /// Wieland's item number.
    pub item: &'static str,
    /// Operating pressure, bar (the catalogue's: 3 × safety on soft
    /// tube, Rm 200 N/mm², 100 °C, EN 14726).
    pub bar: u32,
    pub kgm: f64,
}

/// cuprofrio, coils, temper soft: 1/4", 3/8" and 5/8".
pub const TUBES: [Tube; 3] = [
    Tube {
        inch: "1/4\"",
        d: 6.35,
        wall: 0.80,
        item: "436106358",
        bar: 169,
        kgm: 0.124,
    },
    Tube {
        inch: "3/8\"",
        d: 9.52,
        wall: 0.80,
        item: "436109528",
        bar: 109,
        kgm: 0.195,
    },
    Tube {
        inch: "5/8\"",
        d: 15.87,
        wall: 0.80,
        item: "436115878",
        bar: 63,
        kgm: 0.337,
    },
];

/// The tube nearest an outside diameter (Midea prints Φ15.9 for 5/8").
pub fn tube(d: f64) -> &'static Tube {
    TUBES
        .iter()
        .min_by(|a, b| (a.d - d).abs().total_cmp(&(b.d - d).abs()))
        .unwrap_or(&TUBES[0])
}

/// The set's liquid and gas tube: the liquid is the pipe's size, the gas
/// its outside diameter.
pub fn tubes(p: &Pipe) -> (&'static Tube, &'static Tube) {
    (tube(p.nominal_mm), tube(p.outer_mm))
}

/// One line of the take-off: item, size, metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub item: String,
    pub size: String,
    pub length: f64,
}

fn mm(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

/// What `length` metres of the set `p` take: both tubes, their
/// insulation and the communication cable, each as long as the run.
pub fn bill(p: &Pipe, length: f64) -> Vec<Line> {
    let (liquid, gas) = tubes(p);
    let tube_line = |what: &str, t: &Tube| Line {
        item: format!(
            "Rúrka Cu {what} {} – Wieland cuprofrio, mäkká, kotúč 50 m, STN EN 12735-1 (č. {})",
            t.inch, t.item
        ),
        size: format!("{} x {}", mm(t.d), mm(t.wall)),
        length,
    };
    let insulation = |what: &str, t: &Tube| Line {
        item: format!(
            "Izolácia rúrky {what} – uzavretá penová, trieda B1, odolnosť nad 120 °C (Midea)"
        ),
        size: format!(
            "Ø{}, hr. min. {:.0} mm",
            mm(t.d),
            refrigerant_insulation_mm(t.d)
        ),
        length,
    };
    vec![
        tube_line("kvapalina", liquid),
        tube_line("plyn", gas),
        insulation("kvapaliny", liquid),
        insulation("plynu", gas),
        Line {
            item: "Komunikačný kábel vnútorná – vonkajšia jednotka, 3-žilový tienený (svorky P, Q, E; Midea)"
                .into(),
            size: String::new(),
            length,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(liquid: f64) -> Pipe {
        let t = crate::pipe_types::by_id("CUCH").unwrap();
        let s = t.size(liquid).unwrap();
        Pipe {
            level: creabim_core::ElementId::new(),
            system: "CH".into(),
            start: glam::DVec3::ZERO,
            end: glam::DVec3::X * 4.0,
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
        }
    }

    #[test]
    fn the_set_is_wielands_tubes_with_midea_insulation_and_cable() {
        let p = set(6.35);
        let (l, g) = tubes(&p);
        assert_eq!((l.item, g.item), ("436106358", "436115878"));
        let b = bill(&p, 4.0);
        assert_eq!(b.len(), 5);
        assert!(b.iter().all(|x| x.length == 4.0));
        assert_eq!(b[2].size, "Ø6,35, hr. min. 15 mm");
        assert_eq!(b[3].size, "Ø15,87, hr. min. 20 mm");
        assert_eq!(tubes(&set(9.52)).0.item, "436109528");
        // its own insulation is the gas tube's, the thicker
        assert_eq!(p.insulation(), 20.0);
    }
}
