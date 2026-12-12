//! Manage › Element library (George 2026-12-05): the library of elements
//! the program checked as it started (types of pipe with their fittings
//! so far, see [`creabim_services::extlib`]): its folders, what each
//! file gave, which items replace built-in ones and which were left out
//! and why; a folder to choose (a shared one). The program's own items
//! are in its own library folder too (written there as it starts, see
//! [`creabim_services::extlib::write_built_in`]), to copy and change.

use super::CreaBimApp;
use creabim_services::extlib::{self, Outcome};
use creabim_services::pipe_types;
use eframe::egui::{self, Vec2};

/// The window's state, while it is open.
#[derive(Clone, Debug, Default)]
pub struct LibraryUi {
    /// Also list the files the same as the built-in items (all of the
    /// program's own folder, unless changed).
    show_same: bool,
    /// A maker's IFC file read, its objects to add to the library.
    ifc: Option<IfcObjects>,
    /// Revit families being read (on a thread of their own: a family
    /// takes some seconds without Revit), the result when done.
    reading: Option<Reading>,
}

/// Where the thread reading Revit families leaves what it read.
type Reading = std::sync::Arc<std::sync::Mutex<Option<Result<IfcObjects, String>>>>;

/// The objects read from a maker's IFC file, each to add or not, with
/// what could not be read.
#[derive(Clone, Debug)]
struct IfcObjects {
    file: String,
    schema: String,
    objects: Vec<(creabim_core::objects::CatalogueObject, bool)>,
    notes: Vec<String>,
    /// The object whose pipe connections are shown to edit.
    editing: Option<usize>,
}

/// The largest IFC file read into the library, bytes.
const MAX_IFC: u64 = 256 << 20;

/// Read a maker's IFC file at `path` into objects of the library.
fn read_ifc(path: &std::path::Path) -> Result<IfcObjects, String> {
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_IFC {
        return Err(format!("the file is larger than {} MB", MAX_IFC >> 20));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    let file = path
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let r = creabim_ifc::import_library_objects(&text, &file).map_err(|e| e.to_string())?;
    Ok(IfcObjects {
        file,
        schema: r.schema,
        objects: r.objects.into_iter().map(|c| (c, true)).collect(),
        notes: r.notes,
        editing: None,
    })
}

/// Where CreaBIM's add-in for Revit writes the families it exports.
pub fn revit_export_dir() -> Option<std::path::PathBuf> {
    crate::files::settings_dir().map(|d| d.join("revit-export"))
}

/// Read the families chosen (`paths`: files the Revit add-in wrote, or the
/// families themselves, whose exported files are looked up in
/// [`revit_export_dir`]) into objects of the library.
fn read_revit(paths: &[std::path::PathBuf]) -> Result<IfcObjects, String> {
    let mut out = IfcObjects {
        file: String::new(),
        schema: String::new(),
        objects: vec![],
        notes: vec![],
        editing: None,
    };
    let mut names = vec![];
    let mut keys: std::collections::BTreeSet<String> = Default::default();
    for path in paths {
        let name = path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_rfa = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("rfa"));
        let file = if is_rfa {
            let stem = path
                .file_stem()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            // exported by the add-in in Revit since the family last changed:
            // that (with its connections); else read without Revit
            let modified =
                |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            match revit_export_dir()
                .map(|d| d.join(format!("{stem}{}", creabim_ifc::REVIT_FILE_ENDING)))
                .filter(|f| f.is_file() && modified(f) >= modified(path))
            {
                Some(f) => f,
                None => {
                    match read_rfa(path) {
                        Ok(r) => {
                            if out.schema.is_empty() {
                                out.schema = r.schema.clone();
                            }
                            take(&mut out, &mut keys, r);
                            names.push(name);
                        }
                        Err(e) => out.notes.push(format!("{name}: {e}")),
                    }
                    continue;
                }
            }
        } else {
            path.clone()
        };
        let len = std::fs::metadata(&file).map_err(|e| e.to_string())?.len();
        if len > MAX_IFC {
            out.notes.push(format!(
                "{name}: the file is larger than {} MB",
                MAX_IFC >> 20
            ));
            continue;
        }
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        match creabim_ifc::import_revit_family(&text) {
            Ok(r) => {
                if out.schema.is_empty() {
                    out.schema = r.schema.clone();
                }
                take(&mut out, &mut keys, r);
                names.push(name);
            }
            Err(e) => out.notes.push(format!("{name}: {e}")),
        }
    }
    if names.is_empty() && out.objects.is_empty() {
        return Err(out.notes.join("; "));
    }
    out.file = names.join(", ");
    Ok(out)
}

/// The objects and notes of one family into those read so far: two
/// families may give one code, each keeps its own.
fn take(
    out: &mut IfcObjects,
    keys: &mut std::collections::BTreeSet<String>,
    r: creabim_ifc::LibraryObjects,
) {
    out.notes.extend(r.notes);
    for mut c in r.objects {
        let base = c.key.clone();
        let mut n = 2;
        while keys.contains(&c.key) {
            c.key = format!("{base}-{n}");
            n += 1;
        }
        c.object.catalogue = Some(c.key.clone());
        keys.insert(c.key.clone());
        out.objects.push((c, true));
    }
}

/// CreaBIM's reader of Revit families without Revit (tools/rfa-reader),
/// carried beside the program; `CREABIM_RFA_READER` names another.
fn rfa_reader() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("CREABIM_RFA_READER") {
        return Some(p.into());
    }
    let exe = std::env::current_exe().ok()?;
    let name = if cfg!(windows) {
        "creabim-rfa.exe"
    } else {
        "creabim-rfa"
    };
    Some(exe.parent()?.join(name)).filter(|p| p.is_file())
}

/// The longest a family is read, seconds (one takes some seconds).
const RFA_TIMEOUT: u64 = 180;

/// Read the Revit family at `path` without Revit: the reader writes what
/// it reads of it, this turns that into objects of the library. The reader
/// runs as a program of its own, so a family it cannot cope with never
/// takes CreaBIM down with it.
fn read_rfa(path: &std::path::Path) -> Result<creabim_ifc::LibraryObjects, String> {
    use std::io::Read;
    let reader = rfa_reader().ok_or_else(|| {
        "the reader of Revit families (creabim-rfa.exe) is not beside the program: it comes with the program's build".to_string()
    })?;
    let len = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if len > MAX_IFC {
        return Err(format!("the file is larger than {} MB", MAX_IFC >> 20));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let out = std::env::temp_dir().join(format!("creabim-rfa-{}-{stamp}.json", std::process::id()));
    let mut cmd = std::process::Command::new(&reader);
    cmd.arg(path)
        .arg(&out)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window flashing up
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("{}: {e}", reader.display()))?;
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if start.elapsed().as_secs() > RFA_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_file(&out);
                return Err(format!("the family was not read in {RFA_TIMEOUT} s"));
            }
            None => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    };
    let mut why = String::new();
    if let Some(mut e) = child.stderr.take() {
        let _ = (&mut e).take(4096).read_to_string(&mut why);
    }
    let text = std::fs::read(&out);
    let _ = std::fs::remove_file(&out);
    if !status.success() {
        let why = why.trim();
        return Err(if why.is_empty() {
            "the family could not be read without Revit".to_string()
        } else {
            format!("the family could not be read without Revit ({why})")
        });
    }
    let text = text.map_err(|e| e.to_string())?;
    creabim_ifc::import_rfa_read(&String::from_utf8_lossy(&text))
}

impl CreaBimApp {
    /// `library:elements` from the Manage tab: open the window.
    pub(super) fn library_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "library" || arg != "elements" {
            return false;
        }
        if self.library.is_none() {
            let mut l = LibraryUi::default();
            // dev shots: the window with a maker's file read (no dialog)
            if let Some(p) = std::env::var_os("CREABIM_SHOT_LIBRARY_IFC") {
                l.ifc = read_ifc(std::path::Path::new(&p)).ok();
            }
            if let Some(p) = std::env::var_os("CREABIM_SHOT_LIBRARY_RFA") {
                let paths: Vec<_> = std::env::split_paths(&p).collect();
                l.ifc = read_revit(&paths).ok();
                // with the first object's pipe connections showing
                if let Some(i) = l.ifc.as_mut() {
                    i.editing = Some(0);
                }
            }
            let add = l.ifc.is_some() && std::env::var_os("CREABIM_SHOT_LIBRARY_IFC_ADD").is_some();
            self.library = Some(l);
            if add {
                self.add_ifc_objects();
            }
        }
        true
    }

    /// The window, while it is open.
    pub(super) fn library_window(&mut self, ctx: &egui::Context) {
        if self.library.is_none() {
            return;
        }
        let t = crate::i18n::tr;
        let mut open = true;
        let mut pick = false;
        let mut reveal: Option<std::path::PathBuf> = None;
        let mut pick_ifc = false;
        let mut pick_rfa = false;
        let mut install_addin = false;
        let (mut add_ifc, mut drop_ifc) = (false, false);
        // the library was read on its own thread as the program started:
        // asking for the types waits for it, if it is still at it
        let mut groups = vec![
            (
                extlib::PIPE_TYPES,
                "Types of pipe and duct",
                pipe_types::built_in().len(),
                pipe_types::all().len(),
            ),
            (
                extlib::OBJECTS,
                "Objects (fixtures, furniture, devices)",
                creabim_core::catalogue::built_in_starters().len(),
                creabim_core::catalogue::all_starters().len(),
            ),
        ];
        groups.extend(extlib::device_counts());
        // what needs a look first: left out, replacing, added; the same last
        let mut notes = extlib::notes();
        notes.sort_by_key(|n| match n.outcome {
            Outcome::Rejected(_) => 0,
            Outcome::Replaced => 1,
            Outcome::Added => 2,
            Outcome::Same => 3,
        });
        let dirs = extlib::dirs().to_vec();
        let count = |cat: &str, f: fn(&Outcome) -> bool| {
            notes
                .iter()
                .filter(|n| n.category == cat && f(&n.outcome))
                .count()
        };
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::window(t("Element library"))
            .id(egui::Id::new("element.library"))
            .open(&mut open)
            .default_pos(area.center() - Vec2::new(380.0, 300.0))
            .default_size(crate::app::shell::at_least(Vec2::new(760.0, 560.0)))
            .constrain_to(area)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(t(
                        "Everything the program has is in the library. As it starts, the program writes each of its built-in items into its own library folder (one file an item, by category) and reads every item from the library folders: a new item is a new file, not a change of the program. A file changed by hand is never overwritten; it replaces the built-in item with its code where it keeps what drawn projects rely on (a pipe type all its sizes, an object what it is and its connections, a pump its duty, a fan or valve its size, a range of radiators every size it makes, a valve its kind, sizes and presettings, a system its kind of calculation, a material or build-up its name, a chimney, lintel, board, mesh or steel section its size). A new code is added; nothing built in is taken away, so drawn projects open and calculate as before. Every item must name the source of its data. A file that is not sound is left out with the reason, and the program goes on with its own item. Changes of the files take effect at the next start.",
                    ))
                    .weak(),
                );
                ui.add_space(4.0);
                ui.label(egui::RichText::new(t("Folders read")).strong());
                egui::Grid::new("element.library.dirs")
                    .num_columns(3)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        if dirs.is_empty() {
                            ui.label(t("No folder"));
                            ui.end_row();
                        }
                        for d in &dirs {
                            ui.label(d.display().to_string());
                            if d.is_dir() {
                                ui.label(t("found"));
                                if ui.small_button(t("Open the folder")).clicked() {
                                    reveal = Some(d.clone());
                                }
                            } else {
                                ui.label(egui::RichText::new(t("not there (nothing read)")).weak());
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    pick = ui
                        .button(t("Choose a library folder…"))
                        .on_hover_text(t(
                            "A folder of your own (a shared one, say) read after the program's own; read from the next start",
                        ))
                        .clicked();
                    pick_ifc = ui
                        .button(t("Add objects from a maker's IFC file…"))
                        .on_hover_text(t(
                            "Each object of the file (a washbasin, a radiator, a pump) becomes an object of the library: its shape and materials kept in a file of the library's own, its source the maker and model the file names and the file itself. The IFC file is read only now.",
                        ))
                        .clicked();
                    pick_rfa = ui
                        .button(t("Add objects from Revit families…"))
                        .on_hover_text(t(
                            "Each type of a Revit family (.rfa) becomes an object of the library: its shape, its source the maker and model the family names and the family file itself. Revit is not needed: the family is read as it was saved (a type of other sizes only where it could be worked out). Its pipe connections (cold and hot water, sewer, heating) are given here, from the maker's data sheet, before the objects are added. Families exported in Revit with CreaBIM's add-in (tab CreaBIM) bring their materials and connections with them.",
                        ))
                        .clicked();
                    let years = super::revitaddin::built();
                    install_addin = ui
                        .add_enabled(!years.is_empty(), egui::Button::new(t("Install the add-in into Revit")))
                        .on_hover_text(t(
                            "Installs CreaBIM's add-in into each Revit of this computer it is made for (for the current user, no administrator rights): Revit shows the tab CreaBIM with Export of families for CreaBIM from its next start. When Revit asks whether to load it, choose Always Load.",
                        ))
                        .on_disabled_hover_text(t("This build of the program carries no add-in for Revit"))
                        .clicked();
                });
                if self.library.as_ref().is_some_and(|l| l.reading.is_some()) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t("Reading the Revit families…"));
                    });
                    ctx.request_repaint_after(std::time::Duration::from_millis(200));
                }
                if let Some(ifc) = self.library.as_mut().and_then(|l| l.ifc.as_mut()) {
                    ifc_section(ui, ifc, &mut add_ifc, &mut drop_ifc);
                }
                ui.separator();
                // one row a category: what is built in, in use, and what the
                // library's files did
                egui::ScrollArea::vertical()
                    .id_salt("element.library.groups")
                    .max_height(260.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Grid::new("element.library.groups.grid")
                            .num_columns(7)
                            .striped(true)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                for h in [
                                    "Category",
                                    "built in",
                                    "in use",
                                    "added",
                                    "replacing built-in",
                                    "same as built-in",
                                    "Left out of the library",
                                ] {
                                    ui.label(egui::RichText::new(t(h)).strong());
                                }
                                ui.end_row();
                                for (cat, title, built_in, all) in &groups {
                                    let added = count(cat, |o| *o == Outcome::Added);
                                    let replaced = count(cat, |o| *o == Outcome::Replaced);
                                    let same = count(cat, |o| *o == Outcome::Same);
                                    let rejected =
                                        count(cat, |o| matches!(o, Outcome::Rejected(_)));
                                    ui.label(t(title)).on_hover_text(*cat);
                                    for n in [*built_in, *all, added, replaced, same] {
                                        ui.label(n.to_string());
                                    }
                                    if rejected > 0 {
                                        ui.colored_label(
                                            ui.visuals().error_fg_color,
                                            rejected.to_string(),
                                        );
                                    } else {
                                        ui.label("0");
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.add_space(4.0);
                let mut show_same = self.library.as_ref().is_some_and(|l| l.show_same);
                if ui
                    .checkbox(&mut show_same, t("Show the files the same as built-in"))
                    .changed()
                {
                    if let Some(l) = self.library.as_mut() {
                        l.show_same = show_same;
                    }
                }
                let shown: Vec<&extlib::Note> = notes
                    .iter()
                    .filter(|n| show_same || n.outcome != Outcome::Same)
                    .collect();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if notes.is_empty() {
                            ui.label(
                                egui::RichText::new(t(
                                    "The library holds no items: the built-in ones are used.",
                                ))
                                .weak(),
                            );
                            return;
                        }
                        if shown.is_empty() {
                            ui.label(
                                egui::RichText::new(t(
                                    "Every file is the same as the built-in item.",
                                ))
                                .weak(),
                            );
                            return;
                        }
                        egui::Grid::new("element.library.notes")
                            .num_columns(3)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(t("Category")).strong());
                                ui.label(egui::RichText::new(t("File")).strong());
                                ui.label(egui::RichText::new(t("Result")).strong());
                                ui.end_row();
                                for n in &shown {
                                    ui.label(&n.category);
                                    // the file's name, with the item's code
                                    // where a file holds another or several;
                                    // where it lies on hover
                                    let name = n
                                        .from
                                        .rsplit(['/', '\\'])
                                        .next()
                                        .unwrap_or(&n.from);
                                    let code = n.id.rsplit('/').next().unwrap_or(&n.id);
                                    let shown = if code.is_empty()
                                        || name.strip_suffix(".json") == Some(code)
                                    {
                                        name.to_string()
                                    } else {
                                        format!("{name} › {code}")
                                    };
                                    ui.label(shown)
                                        .on_hover_text(format!("{}\n{}", n.from, n.id));
                                    let text = match &n.outcome {
                                        Outcome::Added => egui::RichText::new(t("added")),
                                        Outcome::Replaced => {
                                            egui::RichText::new(t("replaces the built-in item"))
                                        }
                                        Outcome::Same => {
                                            egui::RichText::new(t("same as built-in")).weak()
                                        }
                                        Outcome::Rejected(why) => egui::RichText::new(format!(
                                            "{}: {}",
                                            t("Left out of the library"),
                                            t(why)
                                        ))
                                        .color(ui.visuals().error_fg_color),
                                    };
                                    ui.add(egui::Label::new(text).wrap());
                                    ui.end_row();
                                }
                            });
                    });
            });
        if let Some(d) = reveal {
            if let Err(e) = crate::files::open_folder(&d) {
                self.status = e;
            }
        }
        if pick {
            let mut dialog = crate::files::file_dialog().set_title(t("Element library folder"));
            if let Some(f) = crate::files::library_chosen().or_else(crate::files::library_home) {
                dialog = dialog.set_directory(f);
            }
            if let Some(dir) = dialog.pick_folder() {
                self.status = match crate::files::set_library_chosen(&dir) {
                    Ok(()) => format!(
                        "{} {}",
                        t("The library folder is read from the next start:"),
                        dir.display()
                    ),
                    Err(e) => e.to_string(),
                };
            }
        }
        if pick_ifc {
            let dialog = crate::files::file_dialog()
                .set_title(t("A maker's IFC file"))
                .add_filter("IFC", &["ifc", "IFC"]);
            if let Some(path) = dialog.pick_file() {
                let read = read_ifc(&path);
                crate::actlog::line(format!(
                    "Library: IFC {}: {}",
                    path.display(),
                    match &read {
                        Ok(r) => format!("{} objects, {} notes", r.objects.len(), r.notes.len()),
                        Err(e) => e.clone(),
                    }
                ));
                match read {
                    Ok(r) => {
                        if let Some(l) = self.library.as_mut() {
                            l.ifc = Some(r);
                        }
                    }
                    Err(e) => {
                        self.status = format!("{}: {}", t("Couldn't read the IFC file"), t(&e));
                    }
                }
            }
        }
        if install_addin {
            let r = super::revitaddin::install();
            crate::actlog::line(format!("Library: Revit add-in {r:?}"));
            let years = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
            let mut parts = vec![];
            if !r.done.is_empty() {
                parts.push(format!(
                    "{} Revit {}",
                    t("The add-in is installed into"),
                    years(&r.done)
                ));
            }
            for (y, e) in &r.failed {
                parts.push(format!("Revit {y}: {}", t(e)));
            }
            if !r.not_built.is_empty() {
                parts.push(format!(
                    "{} Revit {}",
                    t("This build has no add-in for"),
                    years(&r.not_built)
                ));
            }
            if parts.is_empty() {
                parts.push(t("No Revit was found on this computer."));
            }
            self.status = parts.join(". ");
        }
        if pick_rfa {
            let mut dialog = crate::files::file_dialog()
                .set_title(t("Revit families"))
                .add_filter(
                    t("Revit families and their export"),
                    &["rfa", "RFA", "json"],
                );
            if let Some(d) = revit_export_dir().filter(|d| d.is_dir()) {
                dialog = dialog.set_directory(d);
            }
            if let Some(paths) = dialog.pick_files() {
                // some seconds a family without Revit: on a thread of its own
                let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
                let (into, ctx2) = (slot.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let read = read_revit(&paths);
                    crate::actlog::line(format!(
                        "Library: Revit {} files: {}",
                        paths.len(),
                        match &read {
                            Ok(r) =>
                                format!("{} objects, {} notes", r.objects.len(), r.notes.len()),
                            Err(e) => e.clone(),
                        }
                    ));
                    if let Ok(mut s) = into.lock() {
                        *s = Some(read);
                    }
                    ctx2.request_repaint();
                });
                if let Some(l) = self.library.as_mut() {
                    l.ifc = None;
                    l.reading = Some(slot);
                }
            }
        }
        let done = self
            .library
            .as_ref()
            .and_then(|l| l.reading.as_ref())
            .and_then(|r| r.lock().ok().and_then(|mut s| s.take()));
        if let Some(read) = done {
            if let Some(l) = self.library.as_mut() {
                l.reading = None;
            }
            match read {
                Ok(r) => {
                    if let Some(l) = self.library.as_mut() {
                        l.ifc = Some(r);
                    }
                }
                Err(e) => {
                    self.status = format!("{}: {}", t("Couldn't read the Revit families"), t(&e));
                }
            }
        }
        if drop_ifc {
            if let Some(l) = self.library.as_mut() {
                l.ifc = None;
            }
        }
        if add_ifc {
            self.add_ifc_objects();
        }
        if !open {
            self.library = None;
        }
    }

    /// Add the objects chosen of the IFC file read to the library.
    fn add_ifc_objects(&mut self) {
        let t = crate::i18n::tr;
        let Some(ifc) = self.library.as_mut().and_then(|l| l.ifc.take()) else {
            return;
        };
        let Some(dir) = crate::files::library_add_dir() else {
            self.status = t("There is no settings folder to keep the library in.");
            return;
        };
        let (mut added, mut failed) = (vec![], vec![]);
        for (c, on) in ifc.objects {
            if !on {
                continue;
            }
            match extlib::add_object(&dir, &c) {
                Ok(a) => {
                    crate::actlog::line(format!("Library: {} {a:?}", c.key));
                    added.push(c.name.clone());
                    self.library_object_added(c);
                }
                Err(e) => {
                    crate::actlog::line(format!("Library: {} not added: {e}", c.key));
                    failed.push(format!("{}: {}", c.name, t(&e)));
                }
            }
        }
        self.status = if failed.is_empty() {
            format!(
                "{} {}. {}",
                t("Added to the element library:"),
                added.join(", "),
                t("They are in the catalogue under From the library.")
            )
        } else {
            format!(
                "{} {}. {} {}",
                t("Added to the element library:"),
                if added.is_empty() {
                    "0".into()
                } else {
                    added.join(", ")
                },
                t("Not added:"),
                failed.join("; ")
            )
        };
        if !added.is_empty() {
            self.catalogue.open = true;
        }
    }
}

/// How an object is placed, as the window names it.
fn mount_label(m: creabim_core::objects::Mount) -> &'static str {
    match m {
        creabim_core::objects::Mount::Wall => "Against a wall",
        creabim_core::objects::Mount::Floor => "Free-standing",
        creabim_core::objects::Mount::Ceiling => "Hung from the ceiling",
    }
}

/// The objects of the IFC file read: each to add or not, its name and
/// source to set, what it is and its size; what could not be read.
fn ifc_section(ui: &mut egui::Ui, ifc: &mut IfcObjects, add: &mut bool, cancel: &mut bool) {
    let t = crate::i18n::tr;
    ui.group(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "{} {} ({})",
                t("Objects of the file"),
                ifc.file,
                ifc.schema
            ))
            .strong(),
        );
        if ifc.objects.is_empty() {
            ui.label(t("The file holds no object CreaBIM can read."));
        }
        egui::ScrollArea::both()
            .id_salt("element.library.ifc")
            .max_height(180.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Grid::new("element.library.ifc.grid")
                    .num_columns(8)
                    .striped(true)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        for h in ["", "Connections", "Name", "Source of the data", "Group", "How placed", "IFC class", "Size"] {
                            ui.label(egui::RichText::new(t(h)).strong());
                        }
                        ui.end_row();
                        for (i, (c, on)) in ifc.objects.iter_mut().enumerate() {
                            ui.checkbox(on, "").on_hover_text(c.key.as_str());
                            let n = creabim_ifc::connections_of(c).len();
                            let open = ifc.editing == Some(i);
                            if ui
                                .selectable_label(open, format!("{n} ›"))
                                .on_hover_text(t("Show the pipe connections to give or change"))
                                .clicked()
                            {
                                ifc.editing = if open { None } else { Some(i) };
                            }
                            ui.add_sized([180.0, 20.0], egui::TextEdit::singleline(&mut c.name));
                            ui.add_sized([260.0, 20.0], egui::TextEdit::singleline(&mut c.source));
                            let o = &mut c.object;
                            egui::ComboBox::from_id_salt(("element.library.group", c.key.as_str()))
                                .selected_text(t(o.category.label()))
                                .show_ui(ui, |ui| {
                                    for g in creabim_core::objects::ObjectCategory::ALL {
                                        ui.selectable_value(&mut o.category, g, t(g.label()));
                                    }
                                });
                            egui::ComboBox::from_id_salt(("element.library.mount", c.key.as_str()))
                                .selected_text(t(mount_label(o.mount)))
                                .show_ui(ui, |ui| {
                                    for m in creabim_core::objects::Mount::ALL {
                                        ui.selectable_value(&mut o.mount, m, t(mount_label(m)));
                                    }
                                });
                            ui.label(format!("{} {}", c.object.ifc.class, c.object.ifc.predefined));
                            let s = c.object.size();
                            ui.label(format!(
                                "{} × {} × {}",
                                crate::units::len(s.x),
                                crate::units::len(s.y),
                                crate::units::len(s.z)
                            ));
                            ui.end_row();
                        }
                    });
            });
        if let Some(c) = ifc.editing.and_then(|i| ifc.objects.get_mut(i)).map(|o| &mut o.0) {
            connections_section(ui, c);
        }
        for n in &ifc.notes {
            ui.label(egui::RichText::new(t(n)).weak());
        }
        let chosen: Vec<_> = ifc.objects.iter().filter(|o| o.1).collect();
        let sound = !chosen.is_empty()
            && chosen
                .iter()
                .all(|o| !o.0.source.trim().is_empty() && !o.0.name.trim().is_empty());
        ui.horizontal(|ui| {
            *add = ui
                .add_enabled(sound, egui::Button::new(t("Add to the library")))
                .on_hover_text(t(
                    "Each object chosen becomes a file of the program's own library folder (objekty), read at every start; it is in the catalogue at once",
                ))
                .on_disabled_hover_text(t("Choose an object; each needs a name and the source of its data"))
                .clicked();
            *cancel = ui.button(t("Cancel")).clicked();
        });
    });
}

/// The pipe connections of object `c` to give or change: each its kind of
/// pipe, size and place (from the maker's data sheet).
fn connections_section(ui: &mut egui::Ui, c: &mut creabim_core::objects::CatalogueObject) {
    let t = crate::i18n::tr;
    let mut list = creabim_ifc::connections_of(c);
    let before = list.clone();
    let size = c.object.size();
    ui.group(|ui| {
        ui.label(egui::RichText::new(format!("{} {}", t("Pipe connections of"), c.name)).strong());
        ui.label(
            egui::RichText::new(t(
                "Where each pipe joins the object, in mm, as the maker's data sheet gives it: across from the middle of its back (to the right +), out from the wall, and the height above the floor of the pipe's end. The water, sewer and heating calculations join pipes there.",
            ))
            .weak(),
        );
        let mut drop = None;
        egui::Grid::new(("element.library.conns", c.key.as_str()))
            .num_columns(6)
            .spacing([10.0, 3.0])
            .show(ui, |ui| {
                for h in ["Pipe", "DN", "Across (mm)", "Out from the wall (mm)", "Height (mm)", ""] {
                    ui.label(egui::RichText::new(t(h)).strong());
                }
                ui.end_row();
                for (k, conn) in list.iter_mut().enumerate() {
                    egui::ComboBox::from_id_salt(("element.library.conn.sys", c.key.as_str(), k))
                        .selected_text(t(system_label(conn.system)))
                        .show_ui(ui, |ui| {
                            for s in creabim_ifc::CONNECTION_SYSTEMS {
                                ui.selectable_value(&mut conn.system, s, t(system_label(s)));
                            }
                        });
                    egui::ComboBox::from_id_salt(("element.library.conn.dn", c.key.as_str(), k))
                        .selected_text(format!("DN {}", conn.dn))
                        .show_ui(ui, |ui| {
                            for d in creabim_ifc::CONNECTION_DNS {
                                ui.selectable_value(&mut conn.dn, d, format!("DN {d}"));
                            }
                        });
                    let mut x = (conn.at.x * 1000.0).round();
                    let mut y = (-conn.at.y * 1000.0).round();
                    let mut z = (conn.at.z * 1000.0).round();
                    ui.add(egui::DragValue::new(&mut x).speed(1.0).range(-5000.0..=5000.0));
                    ui.add(egui::DragValue::new(&mut y).speed(1.0).range(-1000.0..=5000.0));
                    ui.add(egui::DragValue::new(&mut z).speed(1.0).range(-1000.0..=10000.0));
                    conn.at = glam::DVec3::new(x / 1000.0, -y / 1000.0, z / 1000.0);
                    if ui.small_button(t("Remove")).clicked() {
                        drop = Some(k);
                    }
                    ui.end_row();
                }
            });
        if let Some(k) = drop {
            list.remove(k);
        }
        if ui.button(t("Add a connection")).clicked() {
            list.push(creabim_ifc::Connection {
                system: "SV",
                dn: 15,
                at: glam::DVec3::new(0.0, 0.0, (size.z / 2.0 * 100.0).round() / 100.0),
            });
        }
    });
    if list != before {
        creabim_ifc::set_connections(c, &list);
    }
}

/// A kind of pipe as the window names it.
fn system_label(s: &str) -> &'static str {
    match s {
        "SV" => "Cold water (SV)",
        "TV" => "Hot water (TV)",
        "C" => "Circulation (C)",
        "K" => "Sewer (K)",
        "UKP" => "Heating supply",
        "UKS" => "Heating return",
        "P" => "Gas (P)",
        _ => "Cooling (CH)",
    }
}
