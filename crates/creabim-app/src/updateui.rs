//! CreaBIM › Check for updates (George 2026-12-06): the window that asks
//! our fork's releases for a newer build, downloads and checks it, and
//! installs it with a restart once the project is saved; also takes the
//! previous version back. The work itself is in [`crate::update`].

use super::CreaBimApp;
use crate::update::{self, Progress, Release, Version};
use eframe::egui::{self, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

/// Where the update window is.
pub enum UpdateUi {
    /// Asking GitHub.
    Checking(Receiver<Result<Vec<Release>, String>>),
    /// GitHub answered: the newest build after this one, if any, and the
    /// newest of all.
    Found {
        newer: Option<Release>,
        latest: Option<Release>,
    },
    /// Downloading and checking `release`.
    Downloading {
        release: Release,
        progress: Arc<Progress>,
        done: Receiver<Result<Vec<PathBuf>, String>>,
    },
    /// Downloaded, checked and unpacked: to install.
    Ready {
        release: Release,
        programs: Vec<PathBuf>,
    },
    /// Something failed (what, in the person's language).
    Failed(String),
}

/// The running program and the update's folder beside it.
fn here() -> Result<(PathBuf, PathBuf), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder =
        update::folder_of(&exe).ok_or_else(|| crate::i18n::tr("the program has no folder"))?;
    Ok((exe, folder))
}

/// A size in MB, as the window says it.
fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

impl CreaBimApp {
    /// CreaBIM › Check for updates: ask GitHub, on a thread of its own.
    pub(super) fn update_check(&mut self) {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(update::fetch());
        });
        self.update = Some(UpdateUi::Checking(rx));
    }

    /// Start downloading `r` (and unpacking it once checked).
    fn update_download(&mut self, r: Release) {
        let (_, folder) = match here() {
            Ok(h) => h,
            Err(e) => {
                self.update = Some(UpdateUi::Failed(e));
                return;
            }
        };
        if let Err(e) = update::check_writable(&folder) {
            self.update = Some(UpdateUi::Failed(format!(
                "{} {e}",
                crate::i18n::t("CreaBIM cannot write beside its program (a folder such as Program Files needs administrator rights). Download the zip from the releases page instead, or move CreaBIM to a folder of yours:")
            )));
            return;
        }
        let progress = Arc::new(Progress::default());
        let (tx, rx) = mpsc::channel();
        let (p, rel) = (progress.clone(), r.clone());
        std::thread::spawn(move || {
            let got =
                update::download(&rel, &folder.join(update::DOWNLOADED), &p).and_then(|zip| {
                    let out = update::unpack(&zip, &folder.join(update::UNPACKED));
                    // the zip is not needed once unpacked (or refused)
                    let _ = std::fs::remove_file(&zip);
                    out
                });
            let _ = tx.send(got);
        });
        crate::actlog::line(format!("update: downloading {}", r.tag));
        self.update = Some(UpdateUi::Downloading {
            release: r,
            progress,
            done: rx,
        });
    }

    /// Swap the programs `pairs` in (the present ones kept as version
    /// `from`) and close: the new version starts once the window has
    /// closed, with the project open.
    fn update_swap(
        &mut self,
        ctx: &egui::Context,
        pairs: Vec<(PathBuf, PathBuf)>,
        from: Version,
        to: Version,
    ) {
        let Ok((exe, folder)) = here() else {
            return;
        };
        let backup = folder.join(update::BACKUP);
        match update::swap_in(&pairs, &backup, from) {
            Ok(swap) => {
                let args = if std::path::Path::new(&self.path).is_file() {
                    vec![self.path.clone()]
                } else {
                    Vec::new()
                };
                crate::actlog::line(format!(
                    "update: {} swapped in for {}, restarting",
                    to.shown(),
                    from.shown()
                ));
                update::hand_off(update::Handoff {
                    exe,
                    args,
                    swap,
                    from,
                    to,
                    folder,
                });
                self.close_ok = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Err(e) => {
                crate::actlog::line(format!("update: swap failed: {e}"));
                self.update = Some(UpdateUi::Failed(format!(
                    "{} {e}",
                    crate::i18n::t("The programs could not be replaced; nothing was changed:")
                )));
            }
        }
    }

    /// Install the build unpacked: the programs in, the old ones kept.
    fn update_install(&mut self, ctx: &egui::Context, release: &Release, programs: &[PathBuf]) {
        let Ok((exe, folder)) = here() else {
            return;
        };
        let Some(dir) = exe.parent() else {
            return;
        };
        // one version back is kept, not all of them
        update::clear_backup(&folder.join(update::BACKUP));
        let pairs = programs
            .iter()
            .filter_map(|p| {
                let name = p.file_name()?.to_str()?;
                // the app goes where the running one is, whatever its name
                let target = if name == update::PROGRAMS[0] {
                    exe.clone()
                } else {
                    dir.join(name)
                };
                Some((p.clone(), target))
            })
            .collect();
        self.update_swap(ctx, pairs, Version::current(), release.version);
    }

    /// Take the version kept in the backup back.
    fn update_roll_back(&mut self, ctx: &egui::Context, back: Version) {
        let Ok((exe, folder)) = here() else {
            return;
        };
        let Some(dir) = exe.parent() else {
            return;
        };
        let backup = folder.join(update::BACKUP);
        let app = exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(update::PROGRAMS[0])
            .to_string();
        let mut pairs = Vec::new();
        let others = update::PROGRAMS[1..].iter().map(|p| (*p, dir.join(p)));
        for (name, target) in std::iter::once((app.as_str(), exe.clone())).chain(others) {
            let kept = backup.join(update::backup_name(name, back));
            if kept.is_file() {
                pairs.push((kept, target));
            }
        }
        // the backup folder takes the present version in exchange
        self.update_swap(ctx, pairs, Version::current(), back);
    }

    /// The window, while open.
    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        if self.update.is_none() {
            return;
        }
        let t = crate::i18n::tr;
        // what the threads finished
        match self.update.take() {
            Some(UpdateUi::Checking(rx)) => match rx.try_recv() {
                Ok(Ok(list)) => {
                    let now = Version::current();
                    let newer = update::newest(&list, now).cloned();
                    self.update = Some(UpdateUi::Found {
                        newer: newer.clone(),
                        latest: update::latest(&list).cloned(),
                    });
                    // dev shots: the download started at once
                    if let Some(r) =
                        newer.filter(|_| std::env::var_os("CREABIM_SHOT_UPDATE_DOWNLOAD").is_some())
                    {
                        self.update_download(r);
                    }
                }
                Ok(Err(e)) => {
                    self.update = Some(UpdateUi::Failed(format!(
                        "{} {e}",
                        crate::i18n::t("GitHub could not be asked:")
                    )))
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.update = Some(UpdateUi::Checking(rx));
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.update = Some(UpdateUi::Failed(crate::i18n::tr("the check stopped")))
                }
            },
            Some(UpdateUi::Downloading {
                release,
                progress,
                done,
            }) => match done.try_recv() {
                Ok(Ok(programs)) => {
                    crate::actlog::line(format!("update: {} downloaded and checked", release.tag));
                    self.update = Some(UpdateUi::Ready { release, programs });
                }
                Ok(Err(e)) => {
                    crate::actlog::line(format!("update: download failed: {e}"));
                    self.update = Some(UpdateUi::Failed(format!(
                        "{} {e}",
                        crate::i18n::t("The download failed; nothing was changed:")
                    )));
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.update = Some(UpdateUi::Downloading {
                        release,
                        progress,
                        done,
                    });
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.update = Some(UpdateUi::Failed(crate::i18n::tr("the download stopped")))
                }
            },
            other => self.update = other,
        }
        let now = Version::current();
        let kept = here().ok().and_then(|(exe, folder)| {
            let app = exe.file_name()?.to_str()?.to_string();
            update::backup_version(&folder.join(update::BACKUP), &app).map(|(v, _)| v)
        });
        // a new project nothing was done in has nothing to lose
        let untouched =
            self.doc.undo_steps().is_empty() && !std::path::Path::new(&self.path).is_file();
        let unsaved = self.unsaved() && !untouched;
        let installs = update::installs_here();
        let mut open = true;
        let mut act: Option<&'static str> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        super::shell::small_window(t("Update CreaBIM"))
            .id(egui::Id::new("app.update"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(area.center() - Vec2::new(250.0, 150.0))
            .show(ctx, |ui| {
                ui.set_width(500.0);
                ui.label(format!("{} {}", t("This is CreaBIM"), now.shown()));
                ui.add_space(6.0);
                match self.update.as_ref() {
                    Some(UpdateUi::Checking(_)) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(t("Asking our releases on GitHub…"));
                        });
                    }
                    Some(UpdateUi::Found { newer: None, latest }) => {
                        ui.label(egui::RichText::new(t("CreaBIM is up to date.")).strong());
                        if let Some(l) = latest {
                            ui.label(format!(
                                "{} {} ({} UTC)",
                                t("The newest build is"),
                                l.version.shown(),
                                l.built
                            ));
                        }
                    }
                    Some(UpdateUi::Found { newer: Some(r), .. }) => {
                        ui.label(
                            egui::RichText::new(format!("{} {}", t("A new version is ready:"), r.version.shown()))
                                .strong(),
                        );
                        ui.label(format!(
                            "{} {} UTC · {}",
                            t("built"),
                            r.built,
                            mb(r.size)
                        ));
                        ui.add_space(4.0);
                        if installs {
                            ui.label(
                                egui::RichText::new(t("It is downloaded from our releases on GitHub and checked (SHA-256) before anything changes. Your settings, the element library, the norm tables and your projects stay as they are."))
                                    .weak(),
                            );
                            ui.add_space(6.0);
                            if ui.button(t("Download")).clicked() {
                                act = Some("download");
                            }
                        } else {
                            ui.label(t("On this computer it is installed from the releases page."));
                        }
                    }
                    Some(UpdateUi::Downloading { release, progress, .. }) => {
                        let done = progress.done.load(std::sync::atomic::Ordering::Relaxed);
                        ui.label(format!("{} {}…", t("Downloading"), release.version.shown()));
                        ui.add(
                            egui::ProgressBar::new((done as f32 / release.size.max(1) as f32).min(1.0))
                                .text(format!("{} / {}", mb(done), mb(release.size)))
                                .desired_width(480.0),
                        );
                        if ui.button(t("Cancel")).clicked() {
                            progress.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    Some(UpdateUi::Ready { release, .. }) => {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} {} {}",
                                t("Version"),
                                release.version.shown(),
                                t("is downloaded and checked (SHA-256).")
                            ))
                            .strong(),
                        );
                        ui.label(t("Installing closes CreaBIM, puts the new version in place of this one and starts it with your project open. This version is kept in the folder aktualizacia\\zaloha beside the program; if the new one does not start, this one comes back by itself."));
                        ui.add_space(6.0);
                        if unsaved {
                            ui.colored_label(
                                ui.visuals().warn_fg_color,
                                t("Save the project first: installing restarts CreaBIM."),
                            );
                            ui.horizontal(|ui| {
                                if ui.button(t("Save")).clicked() {
                                    act = Some("save");
                                }
                                ui.add_enabled(false, egui::Button::new(t("Install and restart")));
                            });
                        } else if ui.button(t("Install and restart")).clicked() {
                            act = Some("install");
                        }
                    }
                    Some(UpdateUi::Failed(e)) => {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                        ui.add_space(4.0);
                        if ui.button(t("Try again")).clicked() {
                            act = Some("check");
                        }
                    }
                    None => {}
                }
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(t("Releases page"))
                        .on_hover_text(update::RELEASES)
                        .clicked()
                    {
                        act = Some("page");
                    }
                    if let Some(v) = kept.filter(|v| *v != now && installs) {
                        let b = ui
                            .add_enabled(
                                !unsaved,
                                egui::Button::new(format!("{} {}", t("Back to version"), v.shown())),
                            )
                            .on_hover_text(t("Puts the version kept in aktualizacia\\zaloha back and restarts (this one is kept there instead)"))
                            .on_disabled_hover_text(t("Save the project first: installing restarts CreaBIM."));
                        if b.clicked() {
                            act = Some("back");
                        }
                    }
                });
            });
        match act {
            Some("check") => self.update_check(),
            Some("page") => ctx.open_url(egui::OpenUrl::new_tab(update::RELEASES)),
            Some("download") => {
                if let Some(UpdateUi::Found { newer: Some(r), .. }) = self.update.take() {
                    self.update_download(r);
                }
            }
            Some("save") => {
                if std::path::Path::new(&self.path).exists() {
                    self.save();
                } else {
                    self.save_as();
                }
            }
            Some("install") => {
                if let Some(UpdateUi::Ready { release, programs }) = self.update.take() {
                    self.update_install(ctx, &release, &programs);
                    if self.update.is_none() && !update::handing_off() {
                        self.update = Some(UpdateUi::Ready { release, programs });
                    }
                }
            }
            Some("back") => {
                if let Some(v) = kept {
                    self.update_roll_back(ctx, v);
                }
            }
            _ => {}
        }
        if !open {
            if let Some(UpdateUi::Downloading { progress, .. }) = &self.update {
                progress
                    .cancel
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            self.update = None;
        }
    }
}
