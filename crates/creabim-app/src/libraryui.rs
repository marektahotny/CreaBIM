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
}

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
                        "Everything the program has is in the library. As it starts, the program writes each of its built-in items into its own library folder (one file an item, by category) and reads every item from the library folders: a new item is a new file, not a change of the program. A file changed by hand is never overwritten; it replaces the built-in item with its code where it keeps what drawn projects rely on (a pipe type all its sizes, an object what it is and its connections, a pump its duty, a fan or valve its size, a range of radiators every size it makes, a valve its kind, sizes and presettings, a system its kind of calculation). A new code is added; nothing built in is taken away, so drawn projects open and calculate as before. Every item must name the source of its data. A file that is not sound is left out with the reason, and the program goes on with its own item. Changes of the files take effect at the next start.",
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
                });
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
        if !open {
            self.library = None;
        }
    }
}
