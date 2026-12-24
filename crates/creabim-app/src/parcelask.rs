//! The cadastre asked for the parcels of a map package's areas that the
//! map gives no number for (George 2026-12-17: the long profile left the
//! road's parcel empty). Pilon's map writes a parcel's number only where
//! its label lies on the map, so a road running off the map often has
//! none. Cadastre › Map underlays › *Parcel numbers from the cadastre*
//! asks for each such area at a point well inside it (ESKN, register C);
//! the answers are kept beside the map's drawing
//! ([`kataster::ASKED_FILE`]), so the profiles name them from then on,
//! offline and on the command line too.
//!
//! The question holds the plot's coordinates, so it goes out only when
//! the person clicks for it (George 2026-12-24: nothing may be sent to
//! the internet without the user knowing). A project with a long profile
//! only says in the status bar that numbers are missing.

use super::CreaBimApp;
use creabim_exchange::kataster;
use eframe::egui;
use glam::DVec2;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct ParcelAsk {
    /// The person has clicked for the numbers: asked on the next frame.
    wanted: bool,
    /// An asking under way: a second click waits for it.
    busy: Arc<AtomicBool>,
    /// Map drawings said to lack numbers in this session.
    told: HashSet<String>,
    /// The model's revision last looked at.
    seen: u64,
    /// Set by an asking thread when it has kept new answers.
    news: Arc<AtomicBool>,
    /// What the last asking said, for the status bar.
    said: Arc<Mutex<Option<String>>>,
}

impl CreaBimApp {
    /// Ask the cadastre if the person has just clicked for it, take in its
    /// answers when they come, and say once that a long profile's map
    /// lacks numbers. Cheap on a frame without a change: one comparison.
    pub(super) fn unnamed_parcels_news(&mut self, ctx: &egui::Context) {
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
        if std::mem::take(&mut self.parcel_ask.wanted) {
            self.ask_unnamed_parcels(ctx);
        }
        let model = self.doc.model();
        if model.revision() == self.parcel_ask.seen {
            return;
        }
        self.parcel_ask.seen = model.revision();
        if creabim_geom::profiledetail::view(model).is_none() {
            return;
        }
        let mut tell = false;
        for (file, _) in kataster::parcels_to_ask(model) {
            tell |= !file.is_empty() && self.parcel_ask.told.insert(file);
        }
        if tell {
            self.status = crate::i18n::tr(
                "The map gives no number for some parcels: Cadastre > Map underlays > Parcel numbers from the cadastre asks for them.",
            );
        }
    }

    /// `map:parcels` from the Cadastre tab: ask the cadastre for the
    /// numbers the project's maps leave out.
    pub(super) fn parcels_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "map" || arg != "parcels" {
            return false;
        }
        self.parcel_ask.wanted = true;
        true
    }

    fn ask_unnamed_parcels(&mut self, ctx: &egui::Context) {
        if self.parcel_ask.busy.load(Ordering::Acquire) {
            return;
        }
        let model = self.doc.model();
        let mut jobs: Vec<(String, Vec<(DVec2, DVec2)>)> = vec![];
        for (file, points) in kataster::parcels_to_ask(model) {
            let at: Vec<(DVec2, DVec2)> = points
                .iter()
                .filter_map(|(p, m)| Some((*p, creabim_core::mapgroup::sjtsk_of(model, *m)?)))
                .collect();
            if !file.is_empty() && !at.is_empty() && jobs.iter().all(|(f, _)| *f != file) {
                jobs.push((file, at));
            }
        }
        if jobs.is_empty() {
            self.status = crate::i18n::tr(
                "No parcel of the project's map lacks a number: nothing was asked.",
            );
            return;
        }
        self.status = crate::i18n::tr("Asking the cadastre for the parcel numbers…");
        self.parcel_ask.busy.store(true, Ordering::Release);
        let (busy, news, said, ctx) = (
            self.parcel_ask.busy.clone(),
            self.parcel_ask.news.clone(),
            self.parcel_ask.said.clone(),
            ctx.clone(),
        );
        std::thread::spawn(move || {
            let text = ask_all(&jobs);
            if let Ok(mut s) = said.lock() {
                *s = Some(text);
            }
            busy.store(false, Ordering::Release);
            news.store(true, Ordering::Release);
            ctx.request_repaint();
        });
    }
}

/// Ask for every point of `jobs` (a map drawing's file; its points in the
/// drawing and in S-JTSK), keep the answers beside each drawing, and say
/// how it went.
fn ask_all(jobs: &[(String, Vec<(DVec2, DVec2)>)]) -> String {
    let mut names: Vec<String> = vec![];
    let mut failed = None;
    'maps: for (file, at) in jobs {
        let mut got: Vec<(DVec2, String)> = vec![];
        for (p, jtsk) in at {
            match ask(*jtsk) {
                Ok(Some(n)) => got.push((*p, n)),
                Ok(None) => {}
                Err(e) => {
                    failed = Some(e);
                    break;
                }
            }
        }
        // what came before a failure is kept too
        if !got.is_empty() {
            match kataster::write_asked(&kataster::asked_path(file), &got) {
                Ok(()) => names.extend(got.into_iter().map(|g| g.1)),
                Err(e) => failed = Some(e.to_string()),
            }
        }
        if failed.is_some() {
            break 'maps;
        }
    }
    if let Some(e) = failed {
        return format!(
            "{}: {e}",
            crate::i18n::tr(
                "The parcel numbers the map leaves out could not be asked from the cadastre"
            )
        );
    }
    if names.is_empty() {
        return crate::i18n::tr("The cadastre gave no number for the parcels the map leaves out.");
    }
    names.sort_by(|a, b| kataster::parcel_order(a, b));
    names.dedup();
    format!(
        "{} {}",
        crate::i18n::tr("Parcel numbers the map leaves out, from the cadastre:"),
        names.join(", ")
    )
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
