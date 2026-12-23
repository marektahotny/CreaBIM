//! "Plot from the cadastre" in Project information: the parcels are read
//! off the map package put in the project (Kataster > Map package: the
//! cadastre's boundaries and numbers), the ones the building stands on
//! ticked; for each ticked one the cadastre's public service is asked at
//! its own number's point for the official area, the sheet of ownership,
//! the district and the kind of land. The plot's fields are then written
//! from all ticked parcels together.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use creabim_core::{ElementKind, Model, ProjectInfo, RefSource};
#[cfg(test)]
use creabim_exchange::kataster::Register;
use creabim_exchange::kataster::{self, MapParcel, Parcel};
use glam::DVec2;

/// A parcel of the map, where it is in S-JTSK, and whether it is part of
/// the plot.
pub(crate) struct Row {
    pub parcel: MapParcel,
    /// Its number's point in S-JTSK (EPSG:5514).
    pub jtsk: DVec2,
    pub on: bool,
    /// The building stands on it.
    pub built: bool,
}

/// The cadastre's answer for a row: its data, or why there is none.
type Answer = Result<Parcel, String>;

pub(crate) struct PlotPick {
    pub rows: Vec<Row>,
    answers: Arc<Mutex<HashMap<usize, Answer>>>,
    asked: Vec<bool>,
    /// What was last written to the project's fields, not to write it
    /// over the user's typing every frame.
    written: String,
}

/// Points of the model (plan, metres) where the building stands: the
/// walls' ends and middles, and the columns, beams, slabs and footings (a
/// steel shelter has no wall at all, George 2026-12-22).
pub(crate) fn building_points(model: &Model) -> Vec<DVec2> {
    let line = |a: DVec2, b: DVec2| vec![a, b, (a + b) / 2.0];
    model
        .iter()
        .flat_map(|e| match &e.kind {
            ElementKind::Wall(w) => line(w.start, w.end),
            ElementKind::Column(c) => vec![c.position],
            ElementKind::Beam(b) => line(b.start, b.end),
            ElementKind::Slab(s) => s.boundary.clone(),
            ElementKind::Footing(f) => line(f.start, f.end),
            _ => vec![],
        })
        .collect()
}

impl PlotPick {
    /// The parcels of the map packages in `model`; an error if it has
    /// none (no map put in, or a map without the cadastre).
    pub fn of_model(model: &Model) -> Result<Self, String> {
        let built = building_points(model);
        let mut rows: Vec<Row> = vec![];
        for e in model.iter() {
            let ElementKind::Reference(r) = &e.kind else {
                continue;
            };
            let RefSource::Dxf { path, unit } = &r.source else {
                continue;
            };
            if r.hidden {
                continue;
            }
            let Ok(d) = crate::trace::dxf_import(path, *unit) else {
                continue;
            };
            for p in kataster::map_parcels(&d) {
                if rows
                    .iter()
                    .any(|q| q.parcel.number == p.number && q.parcel.register == p.register)
                {
                    continue;
                }
                let at = r.place(p.at);
                let Some(jtsk) = creabim_core::mapgroup::sjtsk_of(model, at) else {
                    return Err(crate::i18n::tr(
                        "The project has no S-JTSK origin: put the map package in again, or type the origin.",
                    ));
                };
                let on = built.iter().any(|b| p.holds(r.unplace(*b)));
                rows.push(Row {
                    parcel: p,
                    jtsk,
                    on,
                    built: on,
                });
            }
        }
        if rows.is_empty() {
            return Err(crate::i18n::tr(
                "No parcels of the cadastre in the project's map: put in the map package (Kataster > Map package), then try again.",
            ));
        }
        // the plot's parcels first, then by number
        rows.sort_by(|a, b| {
            b.on.cmp(&a.on)
                .then(kataster::parcel_order(&a.parcel.number, &b.parcel.number))
        });
        let n = rows.len();
        Ok(PlotPick {
            rows,
            answers: Arc::default(),
            asked: vec![false; n],
            written: String::new(),
        })
    }

    /// The cadastre's answer for row `i`, once it has come.
    pub fn answer(&self, i: usize) -> Option<Answer> {
        self.answers.lock().ok()?.get(&i).cloned()
    }

    /// Ask the cadastre (in the background) for each ticked row not asked
    /// yet; `ctx` repaints when an answer comes.
    pub fn ask(&mut self, ctx: &eframe::egui::Context) {
        for (i, row) in self.rows.iter().enumerate() {
            if !row.on || self.asked[i] {
                continue;
            }
            self.asked[i] = true;
            let (answers, ctx) = (self.answers.clone(), ctx.clone());
            let (jtsk, reg, number) = (row.jtsk, row.parcel.register, row.parcel.number.clone());
            std::thread::spawn(move || {
                let got = ask_cadastre(jtsk, reg, &number);
                if let Ok(mut a) = answers.lock() {
                    a.insert(i, got);
                }
                ctx.request_repaint();
            });
        }
    }

    /// Whether every ticked row has its answer.
    pub fn settled(&self) -> bool {
        self.rows
            .iter()
            .enumerate()
            .all(|(i, r)| !r.on || self.answer(i).is_some())
    }

    /// Write the ticked parcels into the plot's fields of `info` once all
    /// of them are answered and anything changed since the last time: the
    /// numbers, the sum of the official areas (an area drawn in the map
    /// only where the cadastre gave none), the sheets of ownership and the
    /// district. The status line for it, when it wrote.
    pub fn write(&mut self, info: &mut ProjectInfo) -> Option<String> {
        if !self.settled() {
            return None;
        }
        let on: Vec<(usize, &Row)> = self.rows.iter().enumerate().filter(|(_, r)| r.on).collect();
        let sig: String = on
            .iter()
            .map(|(i, r)| format!("{i}:{};", r.parcel.number))
            .collect();
        if sig == self.written {
            return None;
        }
        self.written = sig;
        if on.is_empty() {
            return Some(crate::i18n::tr("Tick the parcels of the plot."));
        }
        let mut numbers: Vec<String> = vec![];
        let mut sheets: Vec<String> = vec![];
        let mut area = 0.0;
        let mut area_known = true;
        let mut drawn: Vec<String> = vec![];
        let mut failed: Vec<String> = vec![];
        let mut district: Option<String> = None;
        for (i, r) in &on {
            numbers.push(r.parcel.number.clone());
            match self.answer(*i) {
                Some(Ok(p)) => {
                    match p.area {
                        Some(a) => area += a,
                        None => area_known = false,
                    }
                    if let Some(lv) = p.sheet.filter(|s| !sheets.contains(s)) {
                        sheets.push(lv);
                    }
                    district = district.or(p.district);
                }
                Some(Err(e)) => {
                    failed.push(format!("{} ({e})", r.parcel.number));
                    match r.parcel.drawn_area() {
                        Some(a) => {
                            area += a.round();
                            drawn.push(r.parcel.number.clone());
                        }
                        None => area_known = false,
                    }
                }
                None => {}
            }
        }
        numbers.sort_by(|a, b| kataster::parcel_order(a, b));
        info.parcels = numbers.join(", ");
        info.plot_area = area_known.then_some(area);
        info.ownership_sheet = sheets.join(", ");
        if let Some(d) = district {
            info.cadastre = d;
        }
        let t = crate::i18n::tr;
        let mut s = format!(
            "{}: {} {}, {} {}, {} {}.",
            t("From the map and the cadastre"),
            t("plots no."),
            info.parcels,
            t("area of the plot"),
            info.plot_area
                .map_or("?".into(), |a| format!("{} m²", crate::i18n::num(a, 0))),
            t("sheet of ownership"),
            if info.ownership_sheet.is_empty() {
                "?"
            } else {
                &info.ownership_sheet
            },
        );
        if !failed.is_empty() {
            s += &format!(
                " {}: {}.",
                t("The cadastre gave nothing for"),
                failed.join(", ")
            );
        }
        if !drawn.is_empty() {
            s += &format!(
                " {}: {}.",
                t("Area as drawn in the map, not the official one, for"),
                drawn.join(", ")
            );
        }
        s += &format!(" {}", t("Apply writes it to the project."));
        Some(s)
    }
}

/// The cadastre's public service asked at `jtsk` in register `reg`: the
/// parcel there, which must be the map's `number`.
fn ask_cadastre(jtsk: DVec2, reg: kataster::Register, number: &str) -> Answer {
    // a dev shot's answers, as the service gave them (`<dir>/225_1.xml`)
    let canned = std::env::var("CREABIM_SHOT_ESKN").ok().and_then(|d| {
        std::fs::read_to_string(
            std::path::Path::new(&d).join(format!("{}.xml", number.replace('/', "_"))),
        )
        .ok()
    });
    if let Some(text) = canned {
        return check(&text, reg, number);
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let url = kataster::eskn_url(jtsk.x, jtsk.y, reg);
    let text = agent
        .get(&url)
        .call()
        .map_err(|e| match e {
            // the service itself failing (a fault on its side)
            ureq::Error::Status(code, _) => format!(
                "{} (HTTP {code})",
                crate::i18n::tr("the cadastre's service is out of order for now")
            ),
            ureq::Error::Transport(t) => {
                format!("{} ({t})", crate::i18n::tr("no connection to the cadastre"))
            }
        })?
        .into_string()
        .map_err(|e| e.to_string())?;
    check(&text, reg, number)
}

/// The cadastre's answer `text` read: the parcel, if it is the map's
/// `number`.
fn check(text: &str, reg: kataster::Register, number: &str) -> Answer {
    let p = kataster::parse_eskn(text, reg).ok_or_else(|| crate::i18n::tr("no parcel there"))?;
    match p.number.as_deref() {
        Some(n) if n == number => Ok(p),
        Some(n) => Err(format!(
            "{} {n}",
            crate::i18n::tr("the cadastre has there no.")
        )),
        None => Err(crate::i18n::tr("no parcel there")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use creabim_core::{Element, Reference, Transaction};

    /// A cadastre answer as the service gives it.
    fn answer(number: &str, area: u32, lv: &str) -> String {
        format!(
            r#"<FeatureInfoResponse><FIELDS ČísloparcelyregistraC="{number}" Názovkatastrálnehoúzemia="Suchá nad Parnou" VýmeraSPIvm2="{area}" Názovdruhupozemku="Záhrada" Číslolistuvlastníctva="{lv}"/></FeatureInfoResponse>"#
        )
    }

    /// George 2026-12-23: his steel shelter on a map without parcel
    /// numbers; the cadastre was not asked, as it looked for walls only.
    #[test]
    fn a_steel_structure_says_where_it_stands_by_its_columns() {
        let level = Element::new(
            "L",
            ElementKind::Level(creabim_core::Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let column = creabim_core::Column::new(
            level.id,
            DVec2::new(8.0, 4.86),
            creabim_core::Profile::Rectangle {
                width: 0.08,
                depth: 0.08,
            },
        );
        let m = Model::from_elements(vec![
            level,
            Element::new("Column", ElementKind::Column(column)),
        ])
        .unwrap();
        assert_eq!(building_points(&m), vec![DVec2::new(8.0, 4.86)]);
    }

    #[test]
    fn the_parcels_come_from_the_map_and_the_building_ticks_its_own() {
        let mut doc = creabim_core::Document::from_model(creabim_core::sample::sample_house());
        // the building's extent
        let pts = building_points(doc.model());
        assert!(!pts.is_empty());
        let lo = pts.iter().fold(pts[0], |a, p| a.min(*p)) - DVec2::splat(2.0);
        let hi = pts.iter().fold(pts[0], |a, p| a.max(*p)) + DVec2::splat(2.0);
        // a map in local metres: the building's parcel and the garden
        // beside it, and the road below cut off by the map's edge
        let w = hi.x - lo.x;
        let mut dxf = String::from("0\nSECTION\n2\nENTITIES\n");
        let mut ring = |pts: [DVec2; 4]| {
            dxf += "0\nLWPOLYLINE\n8\nKN_parcely_C\n90\n4\n70\n1\n";
            for p in pts {
                dxf += &format!("10\n{}\n20\n{}\n", p.x, p.y);
            }
        };
        ring([lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)]);
        ring([
            DVec2::new(hi.x, lo.y),
            DVec2::new(hi.x + w, lo.y),
            DVec2::new(hi.x + w, hi.y),
            hi,
        ]);
        let mut text = |t: &str, p: DVec2| {
            dxf += &format!(
                "0\nTEXT\n8\nKN_cisla_C\n10\n{}\n20\n{}\n40\n0.5\n1\n{t}\n",
                p.x, p.y
            );
        };
        text("225/1", lo + DVec2::splat(0.5));
        text("225/2", DVec2::new(hi.x + w / 2.0, (lo.y + hi.y) / 2.0));
        text("486", DVec2::new(lo.x, lo.y - 5.0));
        dxf += "0\nENDSEC\n0\nEOF\n";
        let dir = std::env::temp_dir().join(format!("creabim-plotpick-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("situacia.dxf");
        std::fs::write(&path, dxf).unwrap();
        let source = RefSource::Dxf {
            path: path.to_string_lossy().into(),
            unit: Some(1.0),
        };
        let shown = crate::trace::read(doc.model(), &source);
        let b = crate::trace::bounds_of(&source, &shown).unwrap();
        let mut r = Reference::new(source, vec![]);
        r.in_place(b);
        doc.commit(Transaction::new("map").insert(Element::new("map", ElementKind::Reference(r))))
            .unwrap();
        let mut info = ProjectInfo {
            sjtsk: Some([-542609.27, -1254225.98]),
            ..Default::default()
        };
        doc.commit(creabim_core::set_project(doc.model(), info.clone()))
            .unwrap();

        let mut pick = PlotPick::of_model(doc.model()).unwrap();
        let names: Vec<(&str, bool)> = pick
            .rows
            .iter()
            .map(|r| (r.parcel.number.as_str(), r.on))
            .collect();
        // the building's parcel first and ticked, not the road
        assert_eq!(names, [("225/1", true), ("225/2", false), ("486", false)]);
        // each asked at its own number's point in S-JTSK
        let at = pick.rows[0].parcel.at;
        assert!(
            (pick.rows[0].jtsk - DVec2::new(-542609.27 + at.x, -1254225.98 + at.y)).length() < 1e-6
        );

        // the garden ticked too: both parcels, their official areas summed
        pick.rows[1].on = true;
        assert!(pick.write(&mut info).is_none(), "waits for the answers");
        {
            let mut a = pick.answers.lock().unwrap();
            a.insert(0, check(&answer("225/1", 528, "860"), Register::C, "225/1"));
            a.insert(1, check(&answer("225/2", 792, "860"), Register::C, "225/2"));
        }
        assert!(pick.write(&mut info).is_some());
        assert_eq!(info.parcels, "225/1, 225/2");
        assert_eq!(info.plot_area, Some(1320.0));
        assert_eq!(info.ownership_sheet, "860");
        assert_eq!(info.cadastre, "Suchá nad Parnou");
        // written once: the user's typing is not written over
        info.ownership_sheet = "860, 861".into();
        assert!(pick.write(&mut info).is_none());
        assert_eq!(info.ownership_sheet, "860, 861");
        // a parcel the cadastre puts elsewhere is not taken for the map's
        assert!(check(&answer("486", 12946, "2281"), Register::C, "225/1").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn columns_alone_stand_on_a_parcel_too() {
        let mut doc = creabim_core::Document::new();
        let level = creabim_core::Level {
            elevation: 0.0,
            height: 3.0,
        };
        let level = Element::new("1. NP", ElementKind::Level(level));
        let column = creabim_core::Column {
            level: level.id,
            position: DVec2::new(3.0, 4.0),
            profile: creabim_core::Profile::Rectangle {
                width: 0.1,
                depth: 0.1,
            },
            rotation: 0.0,
            base_offset: 0.0,
            height: None,
            material: None,
            top: Default::default(),
            section: None,
            in_wall: None,
            wrap: None,
            piece: None,
            mark_at: None,
            framing: None,
            rebar: None,
        };
        doc.commit(
            Transaction::new("columns")
                .insert(level)
                .insert(Element::new("S1", ElementKind::Column(column))),
        )
        .unwrap();
        assert_eq!(building_points(doc.model()), [DVec2::new(3.0, 4.0)]);
    }

    #[test]
    fn a_project_without_a_map_has_no_parcels_to_pick() {
        let m = Model::default();
        assert!(PlotPick::of_model(&m).is_err());
    }
}
