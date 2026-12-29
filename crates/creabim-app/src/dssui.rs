//! The data standard for buildings (DSS) in the app: the class of the
//! selected element and its properties in Properties, where another class
//! can be picked and the values the model doesn't know typed in; and the
//! check of the whole model (Project › Dátový štandard), which lists what
//! has no class and what lacks a value the project's stage asks for.
//! What is typed in is project data ([`creabim_core::dss::DssData`]);
//! every change is one transaction.

use super::*;
use creabim_core::dss::{self, DssData, Group, Source};

/// The check window's state, for the session.
#[derive(Default)]
pub(super) struct DssUi {
    pub open: bool,
    /// Show every property of the class, not only the required ones and
    /// those with a value.
    pub all: bool,
    /// The last check, worked out when the window opens or on Check again.
    check: Option<dss::Check>,
    /// The measures and marks of the model, for the revision they were
    /// worked out for: Properties shows them every frame.
    cx: Option<(u64, std::rc::Rc<dss::Ctx>)>,
    /// The newer standard asked of dss.ardit.cz (George 2026-12-11).
    online: Option<std::sync::Arc<std::sync::Mutex<Online>>>,
    /// The address being typed, before it is kept in the settings.
    url_edit: Option<String>,
}

/// Where the DSS viewer gives the standard, unless the settings name
/// another address (George 2026-12-11: it may move one day).
pub(crate) const DSS_URL: &str = "https://dss.ardit.cz/dss.json";

/// The address the standard is asked of: the one in the settings, or
/// dss.ardit.cz. A bare site ("https://dss.ardit.cz") means its dss.json.
pub(crate) fn dss_url(setting: &str) -> String {
    let u = setting.trim();
    if u.is_empty() {
        return DSS_URL.into();
    }
    let u = if u.contains("://") {
        u.to_string()
    } else {
        format!("https://{u}")
    };
    let rest = u.split_once("://").map_or(u.as_str(), |(_, r)| r);
    if !rest.trim_end_matches('/').contains('/') {
        return format!("{}/dss.json", u.trim_end_matches('/'));
    }
    u
}

/// Why an address can't be asked, in words; `None` when it can.
fn url_problem(setting: &str) -> Option<&'static str> {
    if setting.trim().is_empty() {
        return None;
    }
    let u = dss_url(setting);
    let host = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .map(|r| r.split('/').next().unwrap_or(""));
    match host {
        None => Some("adresa musí začínať https://"),
        Some(h) if h.is_empty() || !h.contains('.') || u.contains(char::is_whitespace) => {
            Some("adresa nie je platná")
        }
        _ => None,
    }
}

/// The standard asked of dss.ardit.cz.
enum Online {
    Busy,
    Failed(String),
    Ready(String, dss::Preview),
    Taken(String),
}

/// Ask dss.ardit.cz for its standard, on a thread of its own.
fn fetch_standard(ctx: &egui::Context, url: String) -> std::sync::Arc<std::sync::Mutex<Online>> {
    let state = std::sync::Arc::new(std::sync::Mutex::new(Online::Busy));
    let out = state.clone();
    let ctx = ctx.clone();
    let _ = std::thread::Builder::new()
        .name("dss-online".into())
        .spawn(move || {
            let got = ureq::AgentBuilder::new()
                .timeout_connect(std::time::Duration::from_secs(15))
                .timeout_read(std::time::Duration::from_secs(60))
                .build()
                .get(&url)
                .set("User-Agent", "CreaBIM")
                .call()
                .map_err(|e| e.to_string())
                .and_then(|r| r.into_string().map_err(|e| e.to_string()))
                .and_then(|text| dss::preview(&text).map(|p| (text, p)));
            if let Ok(mut s) = out.lock() {
                *s = match got {
                    Ok((text, p)) => Online::Ready(text, p),
                    Err(e) => Online::Failed(e),
                };
            }
            ctx.request_repaint();
        });
    state
}

/// The classes that fit an element of this kind: rooms take spaces,
/// everything else components.
fn group_for(kind: &ElementKind) -> Group {
    match kind {
        ElementKind::Room(_) => Group::Space,
        ElementKind::Circuit(_) => Group::System,
        _ => Group::Component,
    }
}

impl CreaBimApp {
    fn dss_ctx(&mut self) -> std::rc::Rc<dss::Ctx> {
        let rev = self.doc.model().revision();
        match &self.dss.cx {
            Some((r, cx)) if *r == rev => cx.clone(),
            _ => {
                let cx = std::rc::Rc::new(dss::Ctx::new(self.doc.model()));
                self.dss.cx = Some((rev, cx.clone()));
                cx
            }
        }
    }

    fn dss_commit(&mut self, data: DssData, label: &str) {
        let tx = dss::write(self.doc.model(), data, label);
        if tx.ops.is_empty() {
            return;
        }
        if let Err(e) = self.doc.commit(tx) {
            self.status = e.to_string();
        }
    }

    /// The selected element's class and properties, in Properties.
    pub(super) fn dss_section(&mut self, ui: &mut egui::Ui, id: ElementId) {
        let classifiable = self.doc.model().get(id).is_some_and(dss::is_classifiable);
        if !classifiable {
            return;
        }
        if !self.prop_header(
            ui,
            "dss",
            "Dátový štandard (DSS)",
            true,
            Some("Trieda prvku podľa dátového štandardu stavieb a vlastnosti, ktoré pre ňu štandard predpisuje. Ide s prvkom do IFC (klasifikácia DSS a sada vlastností DSS)."),
        ) {
            return;
        }
        let cx = self.dss_ctx();
        let model = self.doc.model();
        let Some(e) = model.get(id) else { return };
        let auto = dss::auto_class(model, e);
        let picked = cx.data.of(id).and_then(|x| x.class.clone());
        let current = dss::class_in(model, &cx.data, e);
        let group = current.map_or(group_for(&e.kind), |c| c.group);
        let kind = e.kind.clone();
        // the class
        let mut choice: Option<Option<String>> = None;
        let shown = match (&picked, current) {
            (None, Some(c)) => format!("{} (automaticky)", c.title()),
            (None, None) => "bez triedy".to_string(),
            (Some(code), _) if code.is_empty() => "bez triedy".to_string(),
            (Some(_), Some(c)) => c.title(),
            (Some(code), None) => code.clone(),
        };
        ui.horizontal(|ui| {
            ui.label("Trieda");
            egui::ComboBox::from_id_salt(("dss.class", id))
                .selected_text(shown)
                .width(ui.available_width().max(120.0))
                .show_ui(ui, |ui| {
                    let auto_text = auto.map_or("bez triedy".to_string(), |c| c.title());
                    if ui
                        .selectable_label(picked.is_none(), format!("Automaticky: {auto_text}"))
                        .clicked()
                    {
                        choice = Some(None);
                    }
                    if ui
                        .selectable_label(picked.as_deref() == Some(""), "Bez triedy")
                        .clicked()
                    {
                        choice = Some(Some(String::new()));
                    }
                    ui.separator();
                    let fit = group_for(&kind);
                    for c in dss::classes()
                        .iter()
                        .filter(|c| c.group == fit || c.group == group)
                    {
                        let on = picked.as_deref() == Some(c.code);
                        if ui.selectable_label(on, c.title()).clicked() {
                            choice = Some(Some(c.code.to_string()));
                        }
                    }
                });
        });
        if let Some(choice) = choice {
            let mut data = cx.data.clone();
            data.of_mut(id).class = choice;
            self.dss_commit(data, "Trieda DSS");
            return;
        }
        let Some((class, props)) = dss::filled(self.doc.model(), &cx, e) else {
            return;
        };
        let (entity, predefined) = class.ifc_entity();
        if !entity.is_empty() {
            ui.label(
                egui::RichText::new(format!(
                    "{} · IFC: {}{}",
                    class.group.label(),
                    entity,
                    predefined.map_or(String::new(), |p| format!(" / {p}"))
                ))
                .weak(),
            );
        }
        let phases: Vec<&str> = cx.phases.iter().map(|p| p.label()).collect();
        let missing = props
            .iter()
            .filter(|f| f.required && f.value.is_none())
            .count();
        ui.label(
            egui::RichText::new(format!(
                "Fáza podľa stupňa projektu: {}{}",
                phases.join(", "),
                if missing > 0 {
                    format!(" · chýba {missing} povinných hodnôt")
                } else {
                    String::new()
                }
            ))
            .weak(),
        );
        ui.checkbox(&mut self.dss.all, "Ukázať všetky vlastnosti triedy");
        let all = self.dss.all;
        let mut edit: Option<(String, String)> = None;
        let (label_w, value_w) = columns(ui);
        egui::Grid::new(("dss.props", id))
            .num_columns(2)
            .striped(true)
            .min_col_width(0.0)
            .show(ui, |ui| {
                for f in &props {
                    if !all && !f.required && f.value.is_none() {
                        continue;
                    }
                    let mut name = egui::RichText::new(f.prop.name);
                    if f.required {
                        name = name.strong();
                    }
                    let unit = f.prop.unit();
                    prop_label(ui, name, label_w).on_hover_text(format!(
                        "{}{}{}",
                        f.prop.kind.label(),
                        if unit.is_empty() { "" } else { ", " },
                        unit
                    ));
                    let typed = matches!(f.value, Some((_, Source::Typed)));
                    let hint = match &f.value {
                        Some((v, Source::Model)) => format!("{} (z modelu)", v.shown(f.prop)),
                        Some((v, Source::Calc)) => format!("{} (z výpočtu)", v.shown(f.prop)),
                        Some((dss::Value::Text(why), Source::NotApplicable)) => format!("— {why}"),
                        _ if f.required => "chýba".to_string(),
                        _ => String::new(),
                    };
                    let key = egui::Id::new(("dss.value", id, f.prop.index));
                    let start = if typed {
                        cx.data
                            .of(id)
                            .and_then(|x| x.value(f.prop.name))
                            .unwrap_or("")
                            .to_string()
                    } else {
                        String::new()
                    };
                    let mut text = ui
                        .data_mut(|d| d.get_temp::<String>(key))
                        .unwrap_or_else(|| start.clone());
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut text)
                            .hint_text(hint.clone())
                            .desired_width(value_w),
                    );
                    let r = if text.is_empty() && !hint.is_empty() {
                        r.on_hover_text(hint)
                    } else {
                        r
                    };
                    if r.changed() {
                        ui.data_mut(|d| d.insert_temp(key, text.clone()));
                    }
                    if r.lost_focus() {
                        ui.data_mut(|d| d.remove::<String>(key));
                        if text.trim() != start.trim() {
                            edit = Some((f.prop.name.to_string(), text.clone()));
                        }
                    }
                    ui.end_row();
                }
            });
        // a fence's gates have a class of their own
        if let ElementKind::Fence(f) = &kind {
            for g in dss::fence_gates(self.doc.model(), &cx.phases, f) {
                gate_rows(ui, id, &g, all);
            }
        }
        // and a wall-hung WC's pre-wall
        let model = self.doc.model();
        if let Some(p) = model
            .get(id)
            .and_then(|e| dss::prewall(model, &cx.phases, e))
        {
            gate_rows(ui, id, &p, all);
        }
        if let Some((name, value)) = edit {
            let mut data = cx.data.clone();
            data.of_mut(id).set_value(&name, &value);
            self.dss_commit(data, "Hodnota DSS");
        }
    }

    /// Project › Dátový štandard: what has no class, what lacks a
    /// required value; the building's and the systems' classes and values.
    pub(super) fn dss_window(&mut self, ctx: &egui::Context) {
        if !self.dss.open {
            self.dss.check = None;
            return;
        }
        if self.dss.check.is_none() {
            self.dss.check = Some(dss::check(self.doc.model()));
        }
        let mut open = true;
        let mut select: Option<ElementId> = None;
        let mut recheck = false;
        let mut new_data: Option<(DssData, &'static str)> = None;
        let area = self.mat.area.unwrap_or_else(|| ctx.content_rect());
        let model = self.doc.model();
        let data = dss::data(model);
        let phases: Vec<&str> = dss::project_phases(model)
            .iter()
            .map(|p| p.label())
            .collect();
        let check = self.dss.check.clone().unwrap_or_default();
        crate::app::shell::window("Dátový štandard stavieb (DSS)".to_string())
            .open(&mut open)
            .default_pos(area.min + Vec2::new(60.0, 80.0))
            .constrain_to(area)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "Prvky sú zaradené do tried dátového štandardu stavieb (comBIMe, preložené do slovenčiny). \
                         Povinné vlastnosti sa kontrolujú podľa stupňa projektu (Projekt › Údaje o projekte): {}.",
                        phases.join(", ")
                    ))
                    .weak(),
                );
                // where the standard comes from (George 2026-12-11)
                let folder = dss::dir()
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| "DSS pri programe".into());
                ui.label(egui::RichText::new(format!("{}.", dss::source())).weak());
                // the address it is downloaded from (George 2026-12-11)
                let saved = self.shell.settings.dss_url.clone();
                let mut keep: Option<String> = None;
                ui.horizontal(|ui| {
                    ui.label("Adresa DSS:");
                    let edit = self.dss.url_edit.get_or_insert_with(|| dss_url(&saved));
                    let r = ui.add(
                        egui::TextEdit::singleline(edit)
                            .desired_width(340.0)
                            .hint_text(DSS_URL),
                    )
                    .on_hover_text(
                        "Odkiaľ sa sťahuje dss.json. Ak sa DSS presťahuje na inú stránku, prepíšte adresu \
                         (stačí aj adresa stránky, napr. https://dss.ardit.cz) a stlačte Enter.",
                    );
                    let text = edit.trim().to_string();
                    let problem = url_problem(&text);
                    if r.lost_focus() && problem.is_none() {
                        keep = Some(text.clone());
                    }
                    if let Some(p) = problem {
                        ui.colored_label(ui.visuals().error_fg_color, p);
                    }
                    if dss_url(&text) != DSS_URL
                        && ui
                            .small_button("Pôvodná")
                            .on_hover_text(format!("Vráti adresu {DSS_URL}."))
                            .clicked()
                    {
                        self.dss.url_edit = Some(DSS_URL.into());
                        keep = Some(String::new());
                    }
                });
                if let Some(u) = keep {
                    // the built-in address is kept as none, so it follows the program
                    let u = if u.is_empty() || dss_url(&u) == DSS_URL { String::new() } else { u };
                    if u != self.shell.settings.dss_url {
                        self.shell.settings.dss_url = u;
                        self.shell.settings.store();
                    }
                }
                let url = dss_url(&self.shell.settings.dss_url);
                let host = url.split_once("://").map_or(url.as_str(), |(_, r)| r).split('/').next().unwrap_or("").to_string();
                ui.horizontal(|ui| {
                    let busy = self
                        .dss
                        .online
                        .as_ref()
                        .and_then(|o| o.lock().ok().map(|s| matches!(*s, Online::Busy)))
                        .unwrap_or(false);
                    if ui
                        .add_enabled(!busy, egui::Button::new(format!("Skontrolovať novší DSS na {host}")))
                        .on_hover_text(format!(
                            "Stiahne {url} a ukáže, čo sa zmení. Použije sa až po potvrdení; uloží sa do priečinka {folder}."
                        ))
                        .clicked()
                    {
                        self.dss.online = Some(fetch_standard(ui.ctx(), url.clone()));
                    }
                    if busy {
                        ui.spinner();
                        ui.label("Sťahujem…");
                    }
                });
                // dev shots: a saved dss.json in place of the download
                if self.dss.online.is_none() {
                    if let Some(f) = std::env::var_os("CREABIM_SHOT_DSS_JSON") {
                        let st = match std::fs::read_to_string(f).map_err(|e| e.to_string()).and_then(|t| dss::preview(&t).map(|p| (t, p))) {
                            Ok((t, p)) => Online::Ready(t, p),
                            Err(e) => Online::Failed(e),
                        };
                        self.dss.online = Some(std::sync::Arc::new(std::sync::Mutex::new(st)));
                    }
                }
                let mut take: Option<String> = None;
                if let Some(state) = self.dss.online.clone() {
                    if let Ok(st) = state.lock() {
                        match &*st {
                            Online::Busy => {}
                            Online::Failed(e) => {
                                ui.colored_label(ui.visuals().error_fg_color, format!("DSS sa nepodarilo stiahnuť: {e}"));
                            }
                            Online::Taken(msg) => {
                                ui.label(msg);
                            }
                            Online::Ready(text, p) if !p.newer => {
                                let _ = text;
                                ui.label(format!(
                                    "Na {host} je DSS stiahnutý {}; novší ako ten, ktorý používate ({}), nie je.",
                                    p.edition,
                                    dss::edition()
                                ));
                            }
                            Online::Ready(text, p) => {
                                ui.label(format!(
                                    "Na {host} je novší DSS stiahnutý {} (teraz {}): {} vlastností, triedy CreaBIM {} z {}.",
                                    p.edition,
                                    dss::edition(),
                                    p.props,
                                    p.classes_found,
                                    p.classes_total
                                ));
                                let list = |ui: &mut egui::Ui, title: String, items: &[String]| {
                                    if !items.is_empty() {
                                        egui::CollapsingHeader::new(title).default_open(false).show(ui, |ui| {
                                            ui.label(items.join(", "));
                                        });
                                    }
                                };
                                list(ui, format!("Zmenia sa povinné vlastnosti tried: {}", p.changed.len()), &p.changed);
                                list(ui, format!("Vlastnosti bez slovenského prekladu (ukážu sa po česky): {}", p.untranslated.len()), &p.untranslated);
                                list(ui, format!("Triedy, ktoré nový DSS nemá: {}", p.missing.len()), &p.missing);
                                if ui.button("Použiť nový DSS").clicked() {
                                    take = Some(text.clone());
                                }
                            }
                        }
                    }
                }
                if let Some(text) = take {
                    let msg = match dss::install(&text) {
                        Ok(path) => format!("Nový DSS sa používa ({}), uložený v {}.", dss::edition(), path.display()),
                        Err(e) => format!("Nový DSS sa nepodarilo uložiť: {e}"),
                    };
                    self.dss.online = Some(std::sync::Arc::new(std::sync::Mutex::new(Online::Taken(msg))));
                    self.dss.cx = None;
                    recheck = true;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(format!("Zaradených prvkov: {}", check.classified));
                    ui.label(format!("bez triedy: {}", check.unclassified.len()));
                    ui.label(format!("s chýbajúcimi hodnotami: {}", check.missing.len()));
                    if ui.button("Skontrolovať znova").clicked() {
                        recheck = true;
                    }
                });
                // all of it in sight: the window scrolls, no short box of its
                // own inside it (George 2026-12-15)
                ui.scope(|ui| {
                    // the building
                    egui::CollapsingHeader::new("Budova").default_open(false).show(ui, |ui| {
                        let mut d = data.clone();
                        if let Some((class, props)) = dss::filled_building(model, &d) {
                            let mut code = d.building.class.clone().unwrap_or_default();
                            egui::ComboBox::from_id_salt("dss.building")
                                .selected_text(class.title())
                                .show_ui(ui, |ui| {
                                    for c in dss::classes().iter().filter(|c| c.group == Group::Entity) {
                                        ui.selectable_value(&mut code, c.code.to_string(), c.title());
                                    }
                                });
                            if !code.is_empty() && Some(code.as_str()) != d.building.class.as_deref() {
                                d.building.class = Some(code);
                                new_data = Some((d.clone(), "Trieda DSS budovy"));
                            }
                            if let Some(v) = values_grid(ui, "dss.building.values", &props, &d.building) {
                                d.building.set_value(&v.0, &v.1);
                                new_data = Some((d, "Hodnota DSS budovy"));
                            }
                        }
                    });
                    // the pipe systems in the model
                    let mut codes: Vec<String> = model
                        .iter()
                        .filter_map(|e| match &e.kind {
                            ElementKind::Pipe(p) => Some(p.system.clone()),
                            _ => None,
                        })
                        .collect();
                    codes.sort();
                    codes.dedup();
                    if !codes.is_empty() {
                        egui::CollapsingHeader::new("Systémy rozvodov").default_open(false).show(ui, |ui| {
                            for code in &codes {
                                let mut d = data.clone();
                                let title = dss::system_class_in(&d, code)
                                    .map_or("bez triedy".to_string(), |c| c.title());
                                egui::CollapsingHeader::new(format!("{code} – {}: {title}", dss::system_name(code)))
                                    .id_salt(("dss.sys", code.as_str()))
                                    .show(ui, |ui| {
                                        let mut pick = d.system(code).and_then(|x| x.class.clone()).unwrap_or_default();
                                        egui::ComboBox::from_id_salt(("dss.sys.class", code.as_str()))
                                            .selected_text(title.clone())
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(&mut pick, String::new(), "Automaticky");
                                                for c in dss::classes().iter().filter(|c| c.group == Group::System) {
                                                    ui.selectable_value(&mut pick, c.code.to_string(), c.title());
                                                }
                                            });
                                        let now = d.system(code).and_then(|x| x.class.clone()).unwrap_or_default();
                                        if pick != now {
                                            d.system_mut(code).class = (!pick.is_empty()).then_some(pick);
                                            new_data = Some((d.clone(), "Trieda DSS systému"));
                                        }
                                        if let Some((_, props)) = dss::filled_system(model, &d, code) {
                                            let entry = d.system(code).cloned().unwrap_or_default();
                                            if let Some(v) = values_grid(ui, ("dss.sys.values", code.as_str()), &props, &entry) {
                                                d.system_mut(code).set_value(&v.0, &v.1);
                                                new_data = Some((d, "Hodnota DSS systému"));
                                            }
                                        }
                                    });
                            }
                        });
                    }
                    if !check.unclassified.is_empty() {
                        egui::CollapsingHeader::new(format!("Bez triedy ({})", check.unclassified.len()))
                            .default_open(true)
                            .show(ui, |ui| {
                                for id in check.unclassified.iter().take(300) {
                                    let Some(e) = model.get(*id) else { continue };
                                    if ui.link(format!("{} ({})", e.name, kind_label(&e.kind))).clicked() {
                                        select = Some(*id);
                                    }
                                }
                            });
                    }
                    if !check.outside.is_empty() {
                        egui::CollapsingHeader::new(format!("Štandard pre ne triedu nemá ({})", check.outside.len()))
                            .default_open(false)
                            .show(ui, |ui| {
                                for id in check.outside.iter().take(300) {
                                    let Some(e) = model.get(*id) else { continue };
                                    if ui.link(format!("{} ({})", e.name, kind_label(&e.kind))).clicked() {
                                        select = Some(*id);
                                    }
                                }
                            });
                    }
                    if !check.missing.is_empty() {
                        egui::CollapsingHeader::new(format!("Chýbajúce povinné hodnoty ({})", check.missing.len()))
                            .default_open(true)
                            .show(ui, |ui| {
                                for (id, miss) in check.missing.iter().take(300) {
                                    let Some(e) = model.get(*id) else { continue };
                                    let class = dss::class_in(model, &data, e).map_or(String::new(), |c| c.title());
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.link(format!("{} · {class}", e.name)).clicked() {
                                            select = Some(*id);
                                        }
                                        ui.label(egui::RichText::new(miss.join(", ")).weak());
                                    });
                                }
                            });
                    }
                });
            });
        if let Some((d, label)) = new_data {
            self.dss_commit(d, label);
        }
        if let Some(id) = select {
            self.selection.set(Some(id));
        }
        if recheck {
            self.dss.check = None;
        }
        if !open {
            self.dss.open = false;
            self.dss.check = None;
        }
    }
}

/// What an element is, in a few words.
fn kind_label(k: &ElementKind) -> &'static str {
    match k {
        ElementKind::Wall(w) if w.curtain.is_some() => "závesná stena",
        ElementKind::Wall(_) => "stena",
        ElementKind::Opening(_) => "otvor",
        ElementKind::Room(_) => "miestnosť",
        ElementKind::Object(_) => "objekt",
        ElementKind::Pipe(_) => "potrubie",
        ElementKind::Valve(_) => "armatúra",
        ElementKind::Site(_) => "terén / pozemok",
        ElementKind::Fence(_) => "plot",
        ElementKind::Flashing(_) => "klampiarsky výrobok",
        ElementKind::Soffit(_) => "podhľad strechy",
        ElementKind::RoofWindow(_) => "strešné okno",
        ElementKind::Part(_) | ElementKind::FreeMesh(_) => "teleso",
        _ => "prvok",
    }
}

/// A grid of properties with their values: typed in, or shown as a hint
/// when the model knows them. Returns the value typed when a field is
/// left with a change.
/// The widths of the names and the values of a property list: they share
/// the width there is, so the names grow with the panel and wrap only at
/// word ends when it is narrow.
fn columns(ui: &egui::Ui) -> (f32, f32) {
    let w = ui.available_width() - ui.spacing().item_spacing.x - 4.0;
    let label = (w * 0.45).clamp(100.0, 300.0);
    (label, (w - label).max(90.0))
}

/// A property's name in a column `w` wide.
fn prop_label(ui: &mut egui::Ui, name: egui::RichText, w: f32) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(w, 0.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(w);
            ui.add(egui::Label::new(name).wrap())
        },
    )
    .inner
}

/// A gate of the fence shown, with its class and what is known of it.
fn gate_rows(ui: &mut egui::Ui, id: ElementId, g: &dss::FencedGate, all: bool) {
    let mut name = g.name.to_string();
    if let Some(c) = name.get(0..1) {
        name = c.to_uppercase() + &name[1..];
    }
    ui.add_space(6.0);
    ui.label(egui::RichText::new(name).strong());
    let (entity, kind) = g.class.ifc_entity();
    ui.label(
        egui::RichText::new(format!(
            "{} · IFC: {entity}{}",
            g.class.title(),
            kind.map_or(String::new(), |k| format!(" / {k}"))
        ))
        .weak(),
    );
    // each row as high as its name or value needs, neither cut
    let (label_w, value_w) = columns(ui);
    ui.push_id(("dss.gate", id, g.gate), |ui| {
        for p in &g.props {
            if !all && !p.required && p.value.is_none() {
                continue;
            }
            let value = p
                .value
                .as_ref()
                .map_or(String::new(), |v| v.0.shown(p.prop));
            ui.horizontal_top(|ui| {
                prop_label(ui, egui::RichText::new(p.prop.name), label_w);
                prop_label(ui, egui::RichText::new(value), value_w);
            });
        }
    });
}

fn values_grid(
    ui: &mut egui::Ui,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    props: &[dss::Filled],
    entry: &dss::Entry,
) -> Option<(String, String)> {
    let mut out = None;
    let (label_w, value_w) = columns(ui);
    egui::Grid::new(salt)
        .num_columns(2)
        .striped(true)
        .min_col_width(0.0)
        .show(ui, |ui| {
            for f in props {
                let mut name = egui::RichText::new(f.prop.name);
                if f.required {
                    name = name.strong();
                }
                prop_label(ui, name, label_w);
                let start = entry.value(f.prop.name).unwrap_or("").to_string();
                let hint = match &f.value {
                    Some((dss::Value::Text(why), Source::NotApplicable)) => format!("— {why}"),
                    Some((v, Source::Model | Source::Calc)) => {
                        format!("{} (z modelu)", v.shown(f.prop))
                    }
                    _ if f.required => "chýba".into(),
                    _ => String::new(),
                };
                let key = egui::Id::new((salt, f.prop.index));
                let mut text = ui
                    .data_mut(|d| d.get_temp::<String>(key))
                    .unwrap_or_else(|| start.clone());
                let r = ui.add(
                    egui::TextEdit::singleline(&mut text)
                        .hint_text(hint.clone())
                        .desired_width(value_w),
                );
                let r = if text.is_empty() && !hint.is_empty() {
                    r.on_hover_text(hint)
                } else {
                    r
                };
                if r.changed() {
                    ui.data_mut(|d| d.insert_temp(key, text.clone()));
                }
                if r.lost_focus() {
                    ui.data_mut(|d| d.remove::<String>(key));
                    if text.trim() != start.trim() {
                        out = Some((f.prop.name.to_string(), text.clone()));
                    }
                }
                ui.end_row();
            }
        });
    out
}

#[cfg(test)]
mod url_tests {
    use super::{dss_url, url_problem, DSS_URL};

    #[test]
    fn the_dss_address_can_be_rewritten() {
        assert_eq!(dss_url(""), DSS_URL);
        assert_eq!(dss_url("  "), DSS_URL);
        assert_eq!(dss_url("https://dss.ardit.cz"), DSS_URL);
        assert_eq!(dss_url("https://dss.ardit.cz/"), DSS_URL);
        assert_eq!(
            dss_url("https://dss.example.sk"),
            "https://dss.example.sk/dss.json"
        );
        assert_eq!(
            dss_url("https://x.sk/data/dss-2027.json"),
            "https://x.sk/data/dss-2027.json"
        );
        assert_eq!(url_problem(""), None);
        assert_eq!(url_problem("https://dss.ardit.cz"), None);
        assert_eq!(dss_url("dss.ardit.cz"), DSS_URL);
        assert_eq!(url_problem("dss.ardit.cz"), None);
        assert!(url_problem("ftp://dss.ardit.cz").is_some());
        assert!(url_problem("https://").is_some());
        assert!(url_problem("https://a b.sk").is_some());
    }
}
