//! The cadastre asked for the parcels of a map package's areas that the
//! map gives no number for (George 2026-12-17: the long profile left the
//! road's parcel empty). Pilon's map writes a parcel's number only where
//! its label lies on the map, so a road running off the map often has
//! none. While the project has a long profile of a connection, each such
//! area is asked once, in the background, at a point well inside it
//! (ESKN, register C); the answers are kept beside the map's drawing
//! ([`kataster::ASKED_FILE`]), so the profiles name them from then on,
//! offline and on the command line too.

use super::CreaBimApp;
use creabim_exchange::kataster;
use eframe::egui;
use glam::DVec2;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct ParcelAsk {
    /// Map drawings asked for (or being asked for) in this session.
    asked: HashSet<String>,
    /// The model's revision last looked at.
    seen: u64,
    /// Set by an asking thread when it has kept new answers.
    news: Arc<AtomicBool>,
    /// What the last asking said, for the status bar.
    said: Arc<Mutex<Option<String>>>,
}

impl CreaBimApp {
    /// Ask for the unnamed areas of the project's maps once the model has
    /// a long profile; redraw when answers come. Cheap on a frame without
    /// a change: one comparison.
    pub(super) fn ask_unnamed_parcels(&mut self, ctx: &egui::Context) {
        if self.parcel_ask.news.swap(false, Ordering::AcqRel) {
            // the parcels' names are not in the model: drawings are
            // built again by hand
            self.drawings.clear();
            self.xray_drawings.clear();
            if let Some(s) = self.parcel_ask.said.lock().ok().and_then(|mut s| s.take()) {
                self.status = s;
            }
            ctx.request_repaint();
        }
        let model = self.doc.model();
        if model.revision() == self.parcel_ask.seen {
            return;
        }
        self.parcel_ask.seen = model.revision();
        if creabim_geom::profiledetail::view(model).is_none() {
            return;
        }
        for (file, points) in kataster::parcels_to_ask(model) {
            if file.is_empty() || !self.parcel_ask.asked.insert(file.clone()) {
                continue;
            }
            let at: Vec<(DVec2, DVec2)> = points
                .iter()
                .filter_map(|(p, m)| Some((*p, creabim_core::mapgroup::sjtsk_of(model, *m)?)))
                .collect();
            if at.is_empty() {
                continue;
            }
            let (news, said, ctx) = (
                self.parcel_ask.news.clone(),
                self.parcel_ask.said.clone(),
                ctx.clone(),
            );
            std::thread::spawn(move || {
                let mut got: Vec<(DVec2, String)> = vec![];
                let mut failed = None;
                for (p, jtsk) in &at {
                    match ask(*jtsk) {
                        Ok(Some(n)) => got.push((*p, n)),
                        Ok(None) => {}
                        Err(e) => {
                            failed = Some(e);
                            break;
                        }
                    }
                }
                let text = match (&failed, got.is_empty()) {
                    (Some(e), _) => Some(format!(
                        "{}: {e}",
                        crate::i18n::tr("The parcel numbers the map leaves out could not be asked from the cadastre")
                    )),
                    (None, false) => {
                        match kataster::write_asked(&kataster::asked_path(&file), &got) {
                            Ok(()) => {
                                let mut names: Vec<&str> = got.iter().map(|g| g.1.as_str()).collect();
                                names.sort_by(|a, b| kataster::parcel_order(a, b));
                                names.dedup();
                                Some(format!(
                                    "{} {}",
                                    crate::i18n::tr("Parcel numbers the map leaves out, from the cadastre:"),
                                    names.join(", ")
                                ))
                            }
                            Err(e) => Some(e.to_string()),
                        }
                    }
                    (None, true) => None,
                };
                if let Ok(mut s) = said.lock() {
                    *s = text;
                }
                news.store(true, Ordering::Release);
                ctx.request_repaint();
            });
        }
    }
}

/// The C parcel's number the cadastre's public service gives at `jtsk`;
/// None where it has none, an error where it could not be asked.
fn ask(jtsk: DVec2) -> Result<Option<String>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let url = kataster::eskn_url(jtsk.x, jtsk.y, kataster::Register::C);
    let text = agent
        .get(&url)
        .call()
        .map_err(|e| match e {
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
    Ok(kataster::parse_eskn(&text, kataster::Register::C).and_then(|p| p.number))
}
