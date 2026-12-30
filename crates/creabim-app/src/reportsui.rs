//! File › Export › Reports for Word (George 2026-12-05): one dialog
//! where the text parts of the documentation are picked and written as
//! .docx, alone or together: A Zoznam dokumentácie, B Súhrnná správa,
//! the technical reports of plumbing (ZTI) and heating (VYK), and the
//! fire safety report (PBS). The same dialog keeps what the reports need
//! and the model does not know: the construction's identification, the
//! design team, and the paragraphs the designer writes himself in place
//! of the program's (`creabim_geom::reports`).

use super::CreaBimApp;
use creabim_core::project::{TeamMember, PROFESSIONS};
use creabim_core::ProjectInfo;
use creabim_geom::reports::{self, Editable, Report};
use eframe::egui::{self, Vec2};

/// The dialog's state.
#[derive(Default)]
pub(crate) struct ReportsUi {
    pub open: bool,
    /// Which of [`Report::ALL`] are written.
    pub chosen: [bool; 5],
    /// The project information being edited.
    draft: Option<ProjectInfo>,
    /// The report whose paragraphs are shown.
    texts_of: usize,
    /// Its paragraphs, as read for (report, model revision).
    texts: Vec<Editable>,
    texts_for: Option<(usize, u64)>,
}

impl ReportsUi {
    pub fn new() -> Self {
        Self {
            chosen: [true; 5],
            ..Default::default()
        }
    }
}

const KIND_LABEL: &str = "Kind of building (decree 59/2025 as amended by 284/2026)";

/// The kind of building, picked from the decree's classes, and a word of
/// warning when the project's code is not one of them.
fn kind_row(ui: &mut egui::Ui, kind: &mut String, hint: &str) {
    use creabim_core::project::{kind_code, kind_fault, KindFault, BUILDING_KINDS};
    let t = crate::i18n::t;
    crate::props::row_wrapped(ui, KIND_LABEL, |ui| {
        let shown = if kind.trim().is_empty() {
            egui::RichText::new(hint).weak()
        } else {
            egui::RichText::new(kind.as_str())
        };
        egui::ComboBox::from_id_salt("reports.kind")
            .selected_text(shown)
            .width(ui.available_width())
            .height(420.0)
            .show_ui(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                ui.selectable_value(kind, String::new(), "-");
                let mut of = ' ';
                for (code, name) in BUILDING_KINDS {
                    let first = code.chars().next().unwrap_or(' ');
                    if first != of {
                        of = first;
                        ui.label(
                            egui::RichText::new(match first {
                                '1' => "1  Budovy",
                                '2' => "2  Inžinierske stavby",
                                _ => "3  Ostatné pozemné stavby",
                            })
                            .strong(),
                        );
                    }
                    let line = format!("{code} – {name}");
                    if ui
                        .selectable_label(kind_code(kind) == code, line.as_str())
                        .clicked()
                    {
                        *kind = line;
                    }
                }
            });
    });
    let said = match kind_fault(kind) {
        None => return,
        Some(KindFault::Retired(now)) => format!(
            "{} {now}",
            t("This code is not used since 1 January 2027 (decree 284/2026). Now:")
        ),
        Some(KindFault::Unknown) => {
            t("The decree 59/2025 has no such code; pick one from the list.").to_string()
        }
    };
    ui.label(egui::RichText::new(said).color(ui.visuals().warn_fg_color));
}

/// The identification rows: label, field, a sample of what goes there.
fn id_fields(d: &mut ProjectInfo) -> [(&'static str, &mut String, &'static str); 7] {
    [
        ("Construction ID", &mut d.building_id, "24XY456"),
        (
            KIND_LABEL,
            &mut d.building_kind,
            "1111 – Jednobytové budovy",
        ),
        (
            "Type of building",
            &mut d.building_type,
            "Jednoduchá stavba",
        ),
        (
            "Character of building",
            &mut d.building_character,
            "Nová stavba",
        ),
        ("Permanence", &mut d.permanence, "Trvalá stavba"),
        (
            "Client's right to the plot",
            &mut d.land_relation,
            "Vlastník",
        ),
        (
            "Client's right to the building",
            &mut d.building_relation,
            "Vlastník",
        ),
    ]
}

/// What the reports print in the identification rows when left empty,
/// worked out from the model (`reports::derived`), in `id_fields` order.
fn id_auto(d: &ProjectInfo) -> [String; 7] {
    [
        d.building_id.clone(),
        d.building_kind.clone(),
        d.building_type.clone(),
        d.building_character.clone(),
        d.permanence.clone(),
        d.land_relation.clone(),
        d.building_relation.clone(),
    ]
}

impl CreaBimApp {
    pub(super) fn open_reports(&mut self) {
        if self.reports_ui.chosen.iter().all(|c| !c) {
            self.reports_ui.chosen = [true; 5];
        }
        self.reports_ui.open = true;
    }

    /// Write the reports ticked into a folder, named as annex 24 of
    /// decree 60/2025 names the files.
    pub(super) fn export_reports_now(&mut self) {
        let chosen: Vec<Report> = Report::ALL
            .into_iter()
            .zip(self.reports_ui.chosen)
            .filter_map(|(r, on)| on.then_some(r))
            .collect();
        if chosen.is_empty() {
            self.status = "Tick the reports to export first.".into();
            return;
        }
        let start = std::path::absolute(&self.path)
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_default();
        let dir = if cfg!(test) {
            Some(start)
        } else {
            crate::files::file_dialog()
                .set_title(crate::i18n::tr("Export reports into…"))
                .set_directory(start)
                .pick_folder()
        };
        let Some(dir) = dir else { return };
        let model = self.doc.model();
        let rev = model
            .project_info()
            .map(|p| p.1.revision_or_first())
            .unwrap_or_else(|| "00".into());
        let mut written = 0;
        let mut failed = None;
        for r in &chosen {
            let name =
                creabim_geom::docset::file_name(&self.sheets_export.prefix, r.number(), &rev)
                    .unwrap_or_else(|| r.number().to_string());
            match std::fs::write(dir.join(format!("{name}.docx")), r.docx(model)) {
                Ok(()) => written += 1,
                Err(e) => failed = Some(e.to_string()),
            }
        }
        self.last_export_dir = Some(dir.clone());
        self.status = match failed {
            Some(e) => format!("Couldn't do that: {e}"),
            None => {
                let dir = dir.display();
                format!("Exported {written} reports to {dir}")
            }
        };
    }

    pub(super) fn reports_window(&mut self, ctx: &egui::Context) {
        if !self.reports_ui.open {
            self.reports_ui.draft = None;
            return;
        }
        let t = crate::i18n::t;
        let current = self
            .doc
            .model()
            .project_info()
            .map(|(_, p)| p.clone())
            .unwrap_or_default();
        let mut draft = self
            .reports_ui
            .draft
            .take()
            .unwrap_or_else(|| current.clone());
        // the paragraphs of the report shown, read again when the model
        // changes
        let rev = self.doc.model().revision();
        let of = self.reports_ui.texts_of.min(Report::ALL.len() - 1);
        if self.reports_ui.texts_for != Some((of, rev)) {
            self.reports_ui.texts = reports::texts(self.doc.model(), Report::ALL[of]);
            self.reports_ui.texts_for = Some((of, rev));
        }
        // what the reports fill in by themselves, worked out again only
        // when the model changed (not every frame)
        let auto = self.memo.get("reports_auto", self.doc.model(), (), || {
            id_auto(&reports::derived(self.doc.model()))
        });
        let mut open = true;
        let mut go = false;
        let mut apply = false;
        let mut close = false;
        let screen = crate::app::shell::window_room(ctx);
        let x = &mut self.reports_ui;
        let prefix = &mut self.sheets_export.prefix;
        super::shell::window(crate::i18n::tr("Reports for Word"))
            .id(egui::Id::new("reports.window"))
            .open(&mut open)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .constrain_to(screen)
            .default_size(crate::app::shell::at_least(Vec2::new(620.0, 560.0)))
            .collapsible(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("reports.scroll")
                    .max_height((ui.available_height() - 48.0).max(200.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(t(
                                "The text parts of the documentation in the form and wording of the office's samples, every figure, product and size from the model and its written calculations. What the program cannot know is marked [doplniť] (yellow in Word).",
                            ))
                            .weak(),
                        );
                        ui.add_space(4.0);
                        for (i, r) in Report::ALL.into_iter().enumerate() {
                            ui.checkbox(&mut x.chosen[i], format!("{}  ({})", r.name(), r.number()));
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button(t("All")).clicked() {
                                x.chosen = [true; 5];
                            }
                            if ui.small_button(t("None")).clicked() {
                                x.chosen = [false; 5];
                            }
                        });
                        crate::props::row(ui, "File names", |ui| {
                            crate::props::fill(
                                ui,
                                egui::TextEdit::singleline(prefix).hint_text("24XY456_PSP_01_1111"),
                            )
                            .on_hover_text(t(
                                "What the files start with, by annex 24 of the decree 60/2025 Z. z. (shared with Export sheets). Empty: the report's number alone, such as B00_SPR.docx.",
                            ));
                        });
                        ui.add_space(6.0);
                        egui::CollapsingHeader::new(t("Identification of the construction"))
                            .id_salt("reports.id")
                            .default_open(true)
                            .show(ui, |ui| {
                                for ((label, v, sample), auto) in
                                    id_fields(&mut draft).into_iter().zip(auto.iter())
                                {
                                    // what gets printed: the project's value, else
                                    // the fill mark beside a sample
                                    let hint = if auto.trim().is_empty() {
                                        format!("[doplniť]   ({sample})")
                                    } else {
                                        auto.clone()
                                    };
                                    if label == KIND_LABEL {
                                        kind_row(ui, v, &hint);
                                        continue;
                                    }
                                    crate::props::row_wrapped(ui, label, |ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(v)
                                                .hint_text(hint)
                                                .desired_width(ui.available_width()),
                                        );
                                    });
                                }
                                ui.label(
                                    egui::RichText::new(t(
                                        "Grey values are worked out from the project and printed as they are; type to replace them.",
                                    ))
                                    .weak(),
                                );
                                ui.label(
                                    egui::RichText::new(t(
                                        "Name, place, client, plot and stage are taken from Project information.",
                                    ))
                                    .weak(),
                                );
                            });
                        egui::CollapsingHeader::new(t("Design team"))
                            .id_salt("reports.team")
                            .show(ui, |ui| team_rows(ui, &mut draft.team));
                        egui::CollapsingHeader::new(t("Annexes (part E)"))
                            .id_salt("reports.annexes")
                            .show(ui, |ui| annex_rows(ui, &mut draft));
                        egui::CollapsingHeader::new(t("Own paragraphs"))
                            .id_salt("reports.texts")
                            .show(ui, |ui| {
                                crate::props::row(ui, "Report", |ui| {
                                    egui::ComboBox::from_id_salt("reports.texts.of")
                                        .selected_text(Report::ALL[of].name())
                                        .show_ui(ui, |ui| {
                                            for (i, r) in Report::ALL.into_iter().enumerate() {
                                                ui.selectable_value(&mut x.texts_of, i, r.name());
                                            }
                                        });
                                });
                                ui.label(
                                    egui::RichText::new(t(
                                        "A paragraph changed here replaces the program's in the report and is kept with the project. A blank line starts a new paragraph, lines starting with \"- \" are a list.",
                                    ))
                                    .weak(),
                                );
                                paragraphs(ui, &x.texts, &mut draft);
                            });
                    });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        go = ui.button(t("Export…")).clicked();
                        apply = ui.button(t("Apply")).clicked();
                        close = ui.button(t("Close")).clicked();
                    });
                });
            });
        let changed = draft != current;
        if changed && (apply || go) {
            let tx = creabim_core::set_project(self.doc.model(), draft.clone());
            let r = self.doc.commit(tx);
            self.report(r, "Project information applied.".to_string());
        }
        if go {
            self.export_reports_now();
        }
        if close || !open {
            self.reports_ui.open = false;
            self.reports_ui.draft = None;
        } else {
            self.reports_ui.draft = Some(draft);
        }
    }
}

/// The annexes the documentation has, ticked in the construction
/// portal's order and numbered E.1, E.2… as ticked.
fn annex_rows(ui: &mut egui::Ui, draft: &mut ProjectInfo) {
    use creabim_core::project::{annex_marks, ANNEXES, DEFAULT_ANNEXES};
    ui.label(
        egui::RichText::new(crate::i18n::t(
            "As the construction portal lists the folders: those ticked are numbered E.1, E.2… one after another.",
        ))
        .weak(),
    );
    let marks = annex_marks(draft);
    let mut chosen: Vec<String> = if draft.annexes.is_empty() {
        DEFAULT_ANNEXES.iter().map(|s| s.to_string()).collect()
    } else {
        draft.annexes.clone()
    };
    let mut changed = false;
    for (code, name) in ANNEXES {
        let mut on = chosen.iter().any(|c| c == code);
        let mark = marks
            .iter()
            .find(|m| m.0 == code)
            .map(|m| m.2.clone())
            .unwrap_or_default();
        // the code its files carry (E00_HLU_001)
        let file = creabim_core::project::annex_file_code(code);
        let label = if mark.is_empty() {
            format!("{name}  ({file})")
        } else {
            format!("{mark}  {name}  ({file})")
        };
        if ui.checkbox(&mut on, label).changed() {
            changed = true;
            chosen.retain(|c| c != code);
            if on {
                chosen.push(code.to_string());
            }
        }
    }
    if changed {
        // kept in the portal's order
        draft.annexes = ANNEXES
            .iter()
            .filter(|a| chosen.iter().any(|c| c == a.0))
            .map(|a| a.0.to_string())
            .collect();
        if draft.annexes.is_empty() {
            // none ticked is kept as none, not the default
            draft.annexes.push(String::new());
        }
    }
}

/// The design team, a row a designer.
fn team_rows(ui: &mut egui::Ui, team: &mut Vec<TeamMember>) {
    let t = crate::i18n::t;
    let mut remove = None;
    egui::Grid::new("reports.team.grid")
        .num_columns(6)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            for h in [
                "First name, titles",
                "Surname",
                "Profession",
                "Licence no.",
                "Address",
            ] {
                ui.label(egui::RichText::new(t(h)).strong());
            }
            ui.label("");
            ui.end_row();
            for (i, m) in team.iter_mut().enumerate() {
                ui.add(egui::TextEdit::singleline(&mut m.first).desired_width(90.0));
                ui.add(egui::TextEdit::singleline(&mut m.last).desired_width(90.0));
                egui::ComboBox::from_id_salt(("reports.team.prof", i))
                    .selected_text(m.profession.clone())
                    .width(70.0)
                    .show_ui(ui, |ui| {
                        // the team's usual ones, then every other of
                        // annex 24 of the decree 60/2025
                        let more = creabim_core::project::ANNEX24_PROFESSIONS
                            .iter()
                            .filter(|p| !PROFESSIONS.iter().any(|q| q.0 == p.0))
                            .map(|p| (p.0, p.2));
                        for (code, name) in PROFESSIONS.into_iter().chain(more) {
                            ui.selectable_value(
                                &mut m.profession,
                                code.to_string(),
                                format!("{code} – {name}"),
                            );
                        }
                    });
                ui.add(egui::TextEdit::singleline(&mut m.licence).desired_width(80.0));
                ui.add(egui::TextEdit::singleline(&mut m.address).desired_width(140.0));
                if ui.small_button("✕").on_hover_text(t("Remove")).clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    if let Some(i) = remove {
        team.remove(i);
    }
    if ui.button(t("Add a designer")).clicked() {
        team.push(TeamMember {
            profession: "ASR".into(),
            ..Default::default()
        });
    }
}

/// The paragraphs of a report, each editable; one written as the
/// program's is not kept.
fn paragraphs(ui: &mut egui::Ui, texts: &[Editable], draft: &mut ProjectInfo) {
    let t = crate::i18n::t;
    for e in texts {
        let own = draft.report_texts.contains_key(&e.key);
        let title = if own {
            format!("{} ✎", e.label)
        } else {
            e.label.clone()
        };
        egui::CollapsingHeader::new(title)
            .id_salt(("reports.text", e.key.as_str()))
            .show(ui, |ui| {
                let mut v = draft
                    .report_texts
                    .get(&e.key)
                    .cloned()
                    .unwrap_or_else(|| e.default.clone());
                let r = ui.add(
                    egui::TextEdit::multiline(&mut v)
                        .desired_rows(4)
                        .desired_width(ui.available_width()),
                );
                if r.changed() {
                    if v == e.default {
                        draft.report_texts.remove(&e.key);
                    } else {
                        draft.report_texts.insert(e.key.clone(), v);
                    }
                }
                if own
                    && ui
                        .small_button(t("The program's text"))
                        .on_hover_text(t("Forget this paragraph: the report writes what the program works out again."))
                        .clicked()
                {
                    draft.report_texts.remove(&e.key);
                }
            });
    }
}
