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
//! the internet without the user knowing). When a long profile is made
//! and numbers are missing, a window asks whether to get them; a project
//! opened with a profile only says so in the status bar.

use super::CreaBimApp;
use creabim_exchange::kataster;
use eframe::egui;
use glam::DVec2;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A map drawing's file, and the points to ask at: in the drawing and in
/// S-JTSK.
type Job = (String, Vec<(DVec2, DVec2)>);

#[derive(Default)]
pub struct ParcelAsk {
    /// The person has clicked for the numbers: asked on the next frame.
    wanted: bool,
    /// An asking under way: a second click waits for it.
    busy: Arc<AtomicBool>,
    /// The window asking whether to get the numbers is open.
    offer: bool,
    /// The project last looked at (its first level) and whether it had a
    /// long profile: one made since is told from one opened.
    before: Option<(creabim_core::ElementId, bool)>,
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
            self.builds.drop_running();
            if let Some(s) = self.parcel_ask.said.lock().ok().and_then(|mut s| s.take()) {
                self.status = s;
            }
            ctx.request_repaint();
        }
        if std::mem::take(&mut self.parcel_ask.wanted) {
            self.ask_unnamed_parcels(ctx);
        }
        self.parcels_window(ctx);
        let model = self.doc.model();
        if model.revision() == self.parcel_ask.seen {
            return;
        }
        self.parcel_ask.seen = model.revision();
        let has = creabim_geom::profiledetail::view(model).is_some();
        let project = model
            .iter()
            .find(|e| matches!(e.kind, creabim_core::ElementKind::Level(_)))
            .map(|e| e.id);
        let made = has && project.is_some_and(|p| self.parcel_ask.before == Some((p, false)));
        self.parcel_ask.before = project.map(|p| (p, has));
        if !has {
            // the profile undone, or another project
            self.parcel_ask.offer = false;
            return;
        }
        if made && !self.parcel_ask.busy.load(Ordering::Acquire) && !jobs_of(model).is_empty() {
            self.parcel_ask.offer = true;
            ctx.request_repaint();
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

    /// The window asked in when a long profile is made: get the numbers the
    /// map leaves out from the cadastre? Nothing is sent before Yes.
    fn parcels_window(&mut self, ctx: &egui::Context) {
        if !self.parcel_ask.offer {
            return;
        }
        let t = crate::i18n::t;
        let (mut yes, mut no) = (false, false);
        egui::Modal::new(egui::Id::new("parcels-ask")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.heading(t("Parcel numbers are missing"));
            ui.add_space(6.0);
            ui.label(t("The map gives no number for some parcels, so the long profile may leave them empty. Get the numbers from the cadastre?"));
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t("Only the coordinates of these parcels are sent, to kataster.skgeodesy.sk. Later you find it in Cadastre > Map underlays > Parcel numbers from the cadastre."))
                    .weak(),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                yes = ui.button(t("Get the numbers")).clicked();
                no = ui.button(t("Not now")).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if yes {
            self.ask_unnamed_parcels(ctx);
        }
        if yes || no {
            self.parcel_ask.offer = false;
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
        let jobs = jobs_of(self.doc.model());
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

/// The project's map drawings with parcels lacking a number: each file, and
/// where to ask, in the drawing and in S-JTSK.
fn jobs_of(model: &creabim_core::Model) -> Vec<Job> {
    let mut jobs: Vec<Job> = vec![];
    for (file, points) in kataster::parcels_to_ask(model) {
        let at: Vec<(DVec2, DVec2)> = points
            .iter()
            .filter_map(|(p, m)| Some((*p, creabim_core::mapgroup::sjtsk_of(model, *m)?)))
            .collect();
        if !file.is_empty() && !at.is_empty() && jobs.iter().all(|(f, _)| *f != file) {
            jobs.push((file, at));
        }
    }
    jobs
}

/// Ask for every point of `jobs` (a map drawing's file; its points in the
/// drawing and in S-JTSK), keep the answers beside each drawing, and say
/// how it went.
fn ask_all(jobs: &[Job]) -> String {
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

#[cfg(test)]
mod tests {
    use creabim_core::{Element, ElementKind, RefSource, Reference, ScheduleCategory};
    use creabim_core::{Transaction, View};
    use eframe::egui;

    /// George 2026-12-24: making a long profile asks whether to get the
    /// numbers the map leaves out; nothing is asked of the cadastre by
    /// itself, and a project opened with a profile brings no window.
    #[test]
    fn making_a_long_profile_offers_the_missing_numbers_and_asks_nothing() {
        let dir = std::env::temp_dir().join(format!("creabim-parcels-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // the plot 199/2, and a road along it whose number the map lacks
        let poly = |layer: &str, closed: u8, pts: &[(i32, i32)]| {
            let mut s = format!(
                "0\nLWPOLYLINE\n8\n{layer}\n90\n{}\n70\n{closed}\n",
                pts.len()
            );
            for (x, y) in pts {
                s += &format!("10\n{x}\n20\n{y}\n");
            }
            s
        };
        let dxf = [
            "0\nSECTION\n2\nENTITIES\n".to_string(),
            poly("KN_parcely_C", 1, &[(0, 0), (20, 0), (20, 30), (0, 30)]),
            poly("KN_parcely_C", 0, &[(-60, -1), (100, -1)]),
            poly(
                "TEREN_vrstevnice",
                1,
                &[(-60, -20), (100, -20), (100, 40), (-60, 40)],
            ),
            "0\nTEXT\n8\nKN_cisla_C\n10\n10\n20\n15\n40\n1\n1\n199/2\n".to_string(),
            "0\nENDSEC\n0\nEOF\n".to_string(),
        ]
        .concat();
        let path = dir.join("situacia.dxf");
        std::fs::write(&path, dxf).unwrap();

        let mut app = crate::app::test_app();
        let info = creabim_core::ProjectInfo {
            sjtsk: Some([-547382.28, -1253318.85]),
            ..Default::default()
        };
        let tx = creabim_core::set_project(app.doc.model(), info);
        app.doc.commit(tx).unwrap();
        let source = RefSource::Dxf {
            path: path.to_string_lossy().into(),
            unit: Some(1.0),
        };
        let map = Element::new(
            "map",
            ElementKind::Reference(Reference::new(source, vec![])),
        );
        app.doc.commit(Transaction::new("map").insert(map)).unwrap();
        assert!(!super::jobs_of(app.doc.model()).is_empty());

        let ctx = egui::Context::default();
        let look = |app: &mut crate::app::CreaBimApp| {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                app.unnamed_parcels_news(&ui.ctx().clone())
            });
            out.textures_delta.clear();
        };
        look(&mut app);
        assert!(!app.parcel_ask.offer, "no profile yet");
        let v = View::schedule(ScheduleCategory::ConnectionProfile);
        let v = Element::new("profil", ElementKind::View(v));
        app.doc.commit(Transaction::new("v").insert(v)).unwrap();
        look(&mut app);
        assert!(app.parcel_ask.offer, "the profile was just made");
        look(&mut app);
        assert!(!app.parcel_ask.busy.load(super::Ordering::Acquire));
        assert!(!creabim_exchange::kataster::asked_path(path.to_str().unwrap()).exists());

        // the same project opened with its profile: the status bar only
        app.parcel_ask = Default::default();
        look(&mut app);
        assert!(!app.parcel_ask.offer);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
