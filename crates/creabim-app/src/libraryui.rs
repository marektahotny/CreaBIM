//! Manage › Element library (George 2026-12-05): the library of elements
//! the program checked as it started (types of pipe with their fittings
//! so far, see [`creabim_services::extlib`]): its folders, what each
//! file gave, which items replace built-in ones and which were left out
//! and why; a folder to choose (a shared one), and the built-in items
//! written out as a pattern to copy and change.

use super::CreaBimApp;
use creabim_services::extlib::{self, Outcome};
use creabim_services::pipe_types;
use eframe::egui::{self, Vec2};

/// The window's state, while it is open.
#[derive(Clone, Debug, Default)]
pub struct LibraryUi {}

impl CreaBimApp {
    /// `library:elements` from the Manage tab: open the window.
    pub(super) fn library_action(&mut self, head: &str, arg: &str) -> bool {
        if head != "library" || arg != "elements" {
            return false;
        }
        if self.library.is_none() {
            self.library = Some(LibraryUi::default());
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
        let mut pattern = false;
        let mut reveal: Option<std::path::PathBuf> = None;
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
                        "The program checks the library folders as it starts and reads every item in them: a new item is a new file, not a change of the program. An item with the code of a built-in one replaces it, keeping what drawn projects rely on (a pipe type all its sizes, an object what it is and its connections, a pump its duty, a fan or valve its size, a range of radiators every size it makes, a valve its kind, sizes and presettings, a system its kind of calculation); a new code is added; nothing built in is taken away, so drawn projects open and calculate as before. Every item must name the source of its data. A file that is not sound is left out with the reason, the program goes on with the built-in items. Changes of the files take effect at the next start.",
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
                    pattern = ui
                        .button(t("Save the built-in items as a pattern"))
                        .on_hover_text(t(
                            "Writes the built-in items into the folder \"vzor\" of the library, which is not read: copy a file from it into the folder of its category (\"potrubia\", \"objekty\", \"cerpadla\", \"ventilatory\", \"ventily-vzt\", \"vyustenia\", \"radiatory\", \"armatury\", \"systemy\"), change it and give it a code (key) of its own",
                        ))
                        .clicked();
                });
                ui.separator();
                for (cat, title, built_in, all) in groups {
                    let added = count(cat, |o| *o == Outcome::Added);
                    let replaced = count(cat, |o| *o == Outcome::Replaced);
                    let same = count(cat, |o| *o == Outcome::Same);
                    let rejected = count(cat, |o| matches!(o, Outcome::Rejected(_)));
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(format!("{} ({cat})", t(title))).strong());
                        ui.label(format!(
                            "{}: {built_in}   {}: {all}   {}: {added}   {}: {replaced}   {}: {same}",
                            t("built in"),
                            t("in use"),
                            t("added"),
                            t("replacing built-in"),
                            t("same as built-in"),
                        ));
                        if rejected > 0 {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                format!("{}: {rejected}", t("Left out of the library")),
                            );
                        }
                    });
                }
                ui.add_space(4.0);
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
                        egui::Grid::new("element.library.notes")
                            .num_columns(3)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(t("Category")).strong());
                                ui.label(egui::RichText::new(t("File")).strong());
                                ui.label(egui::RichText::new(t("Result")).strong());
                                ui.end_row();
                                for n in &notes {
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
        if pattern {
            let base = crate::files::library_chosen().or_else(crate::files::library_home);
            if let Some(base) = base {
                let to = base.join(extlib::PATTERN);
                let written = pipe_types::write_pattern(&to).and_then(|p| {
                    Ok((
                        p,
                        extlib::write_object_pattern(&to)? + extlib::write_device_patterns(&to)?,
                    ))
                });
                self.status = match written {
                    Ok((p, o)) => {
                        let _ = crate::files::open_folder(&to);
                        format!(
                            "{} {p} + {o}: {}",
                            t("Built-in pipe types, objects and devices written as a pattern"),
                            to.display()
                        )
                    }
                    Err(e) => format!("{}: {e}", to.display()),
                };
            }
        }
        if !open {
            self.library = None;
        }
    }
}
