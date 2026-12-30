//! A sweep of the whole app for speed and stability (George 2026-12-30:
//! "odtestuj všetky funkcie na rýchlosť a stabilitu"): every view opened,
//! every menu command run, every tool drawn with and every kind of element
//! edited, on a real project, each whole frame of the window timed and each
//! crash caught.
//!
//! It runs the app as it runs on a desk: the real layout with the 3D view
//! beside a drawing, the workers for the heavy drawings, the states of the
//! web bars. Only the window itself and the graphics card's work are left
//! out of the times.
//!
//! ```text
//! CREABIM_CLASSIC_UI=1 SWEEP_MODEL=house.creabim SWEEP_OUT=dir [SWEEP_ONLY=views,menu,tools,edits]
//! xvfb-run cargo test --profile fast -p creabim-app speedsweep -- --ignored --nocapture
//! ```
//!
//! Each part writes a table: what was done, the longest frame it held the
//! window for, all its frames past 100 ms together, and what they spent.

use super::*;
use std::fmt::Write as _;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

/// A frame past this is felt as a hitch.
const HITCH_MS: f64 = 100.0;

/// What a step held the window for.
#[derive(Default, Clone)]
struct Cost {
    worst: f64,
    frozen: f64,
    frames: usize,
    /// Till the workers were done too.
    settled: f64,
    spans: String,
}

/// Something done to the app within a frame.
type Act<'a> = &'a dyn Fn(&mut CreaBimApp, &egui::Context);

struct Desk {
    app: CreaBimApp,
    ctx: egui::Context,
    frame: eframe::Frame,
    now: f64,
    pointer: egui::Pos2,
    src: String,
    clean: Model,
}

fn graphics() -> egui_wgpu::RenderState {
    use egui_wgpu::wgpu;
    let config = egui_wgpu::WgpuConfiguration::default();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    pollster::block_on(egui_wgpu::RenderState::create(
        &config,
        &instance,
        None,
        egui_wgpu::RendererOptions::default(),
    ))
    .expect("a graphics adapter (mesa-vulkan-drivers)")
}

impl Desk {
    fn open(src: &str) -> Desk {
        creabim_core::document::set_settler(crate::settle);
        let ctx = egui::Context::default();
        let rs = graphics();
        let mut cc = eframe::CreationContext::_new_kittest(ctx.clone());
        cc.wgpu_render_state = Some(rs.clone());
        let mut frame = eframe::Frame::_new_kittest();
        frame.wgpu_render_state = Some(rs);
        let mut app = CreaBimApp::new(&cc);
        app.maximized_once = true;
        app.shell.classic = true;
        app.shell.settings.autosave_minutes = 0;
        app.live_reload = false;
        if let Some(w) = crate::areas::built_in()
            .into_iter()
            .find(|w| w.name == "Drawing")
        {
            app.areas.root = w.root;
        }
        app.open_path(src);
        let clean = app.doc.model().clone();
        let mut d = Desk {
            app,
            ctx,
            frame,
            now: 0.0,
            pointer: egui::pos2(960.0, 540.0),
            src: src.into(),
            clean,
        };
        d.settle();
        d
    }

    /// One frame of the whole window; its time in ms.
    fn frame(&mut self, events: Vec<egui::Event>, act: Option<Act<'_>>) -> f64 {
        self.now += 1.0 / 60.0;
        for e in &events {
            if let egui::Event::PointerMoved(p) = e {
                self.pointer = *p;
            }
        }
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1920.0, 1040.0),
            )),
            max_texture_side: Some(8192),
            time: Some(self.now),
            events,
            ..Default::default()
        };
        let t = Instant::now();
        use eframe::App as _;
        self.app.raw_input_hook(&self.ctx, &mut raw);
        let (app, frame) = (&mut self.app, &mut self.frame);
        let mut out = self.ctx.run_ui(raw, |ui| {
            if let Some(act) = act {
                act(app, &ui.ctx().clone());
            }
            app.ui(ui, frame);
            // what the window sends its web bars on every frame
            let ctx = ui.ctx().clone();
            let n = serde_json::to_string(&app.top_state(&ctx)).map_or(0, |s| s.len())
                + serde_json::to_string(&app.left_state()).map_or(0, |s| s.len())
                + serde_json::to_string(&app.status_state()).map_or(0, |s| s.len());
            std::hint::black_box(n);
        });
        let shapes = std::mem::take(&mut out.shapes);
        std::hint::black_box(self.ctx.tessellate(shapes, out.pixels_per_point));
        out.textures_delta.clear();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        // the software graphics card catches up off the clock
        if let Some(rs) = self.frame.wgpu_render_state() {
            let _ = rs
                .device
                .poll(egui_wgpu::wgpu::PollType::wait_indefinitely());
        }
        ms
    }

    /// The frames of a step: `events` one list a frame, then frames till the
    /// workers are done and nothing changes.
    fn step(&mut self, events: Vec<Vec<egui::Event>>, act: Option<Act<'_>>) -> Cost {
        let _ = crate::actlog::take_slow();
        let t = Instant::now();
        let mut c = Cost::default();
        let add = |c: &mut Cost, ms: f64| {
            c.worst = c.worst.max(ms);
            if ms > HITCH_MS {
                c.frozen += ms;
            }
            c.frames += 1;
        };
        let mut first = true;
        for ev in events {
            let ms = self.frame(ev, act.filter(|_| first));
            first = false;
            add(&mut c, ms);
        }
        let (mut calm, mut n) = (0, 0);
        while calm < 3 && n < 600 {
            let rev = self.app.doc.model().revision();
            let ms = self.frame(vec![], act.filter(|_| first));
            first = false;
            add(&mut c, ms);
            n += 1;
            if self.app.builds.busy() > 0 || self.app.doc.model().revision() != rev {
                calm = 0;
                std::thread::sleep(std::time::Duration::from_millis(5));
            } else {
                calm += 1;
            }
        }
        if calm < 3 {
            eprintln!(
                "NEUSTÁLILO SA: busy {}, revision {}",
                self.app.builds.busy(),
                self.app.doc.model().revision()
            );
        }
        c.settled = t.elapsed().as_secs_f64() * 1000.0;
        c.spans = crate::actlog::take_slow()
            .into_iter()
            .take(6)
            .map(|(w, n, ms)| format!("{w} {ms:.0}x{n}"))
            .collect::<Vec<_>>()
            .join("; ");
        c
    }

    fn settle(&mut self) -> Cost {
        self.step(vec![], None)
    }

    /// Back to the project as it was opened.
    fn restore(&mut self) {
        let view = self.app.active_view;
        self.app.plan.tool = Tool::Select;
        if self.app.doc.model() != &self.clean {
            self.app.load_model(self.clean.clone());
        }
        self.app.selection.clear();
        self.show(view);
    }

    fn reopen(&mut self) {
        let d = Desk::open(&self.src.clone());
        *self = d;
    }

    fn show(&mut self, view: Option<ElementId>) -> Cost {
        let Some(v) = view else { return self.settle() };
        self.step(vec![], Some(&move |app, _| app.active_view = Some(v)))
    }

    fn views(&self) -> Vec<(ElementId, String)> {
        self.app
            .doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::View(_) | ElementKind::Sheet(_)))
            .map(|e| (e.id, e.name.clone()))
            .collect()
    }

    /// The first plan of the kind asked for, by what its name holds.
    fn view_named(&self, has: &[&str]) -> Option<ElementId> {
        let model = self.app.doc.model();
        let v: Vec<_> = self
            .views()
            .into_iter()
            .filter(|(id, _)| {
                matches!(model.get(*id).map(|e| &e.kind),
                    Some(ElementKind::View(v)) if matches!(v.kind, ViewKind::Plan { .. }))
            })
            .collect();
        has.iter()
            .find_map(|h| v.iter().find(|(_, n)| n.to_lowercase().contains(h)))
            .map(|x| x.0)
    }

    /// Where a model point of the drawing in front is on the screen.
    fn at(&self, view: ElementId, p: DVec2) -> egui::Pos2 {
        let i = self
            .app
            .areas
            .root
            .areas()
            .iter()
            .position(|s| *s == crate::areas::Shows::View(view))
            .unwrap_or(0);
        let rect = self
            .app
            .areas
            .rects
            .get(i)
            .copied()
            .unwrap_or(Rect::NOTHING);
        let (c, k) = self
            .app
            .plan
            .area_cameras
            .get(&(i, view))
            .or_else(|| self.app.plan.cameras.get(&view))
            .copied()
            .unwrap_or((DVec2::ZERO, 20.0));
        let turn = creabim_geom::turn::view_turn(self.app.doc.model(), view).to_radians();
        let d = DVec2::from_angle(turn).rotate(p - c) * k as f64;
        egui::pos2(rect.center().x + d.x as f32, rect.center().y - d.y as f32)
    }

    /// The drawing in front looks at `c`, `k` pixels a metre.
    fn look(&mut self, view: ElementId, c: DVec2, k: f32) {
        self.app.plan.cameras.insert(view, (c, k));
        for (key, v) in self.app.plan.area_cameras.iter_mut() {
            if key.1 == view {
                *v = (c, k);
            }
        }
        self.settle();
    }
}

fn button(p: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: p,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    }
}

fn click(p: egui::Pos2) -> Vec<Vec<egui::Event>> {
    vec![
        vec![egui::Event::PointerMoved(p)],
        vec![],
        vec![button(p, true)],
        vec![button(p, false)],
        // clicks far enough apart in time not to be a double click
        vec![],
    ]
}

fn key(k: egui::Key) -> Vec<Vec<egui::Event>> {
    [true, false]
        .map(|pressed| {
            vec![egui::Event::Key {
                key: k,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            }]
        })
        .to_vec()
}

/// Is the `i`-th thing of a part in this run? `SWEEP_SHARD=k/n` splits a
/// part over n runs (at once to look for crashes, one by one to time).
///
/// `SWEEP_NAME` takes only what is named so.
fn mine(i: usize, name: &str) -> bool {
    if std::env::var("SWEEP_NAME").is_ok_and(|n| !name.to_lowercase().contains(&n.to_lowercase())) {
        return false;
    }
    let Ok(s) = std::env::var("SWEEP_SHARD") else {
        return true;
    };
    let Some((k, n)) = s.split_once('/') else {
        return true;
    };
    match (k.parse::<usize>(), n.parse::<usize>()) {
        (Ok(k), Ok(n)) if n > 0 => i % n == k % n,
        _ => true,
    }
}

/// The table of a part of the sweep, written as it goes: a crash of the
/// whole process keeps what was measured.
struct Table {
    path: std::path::PathBuf,
    text: String,
    crashes: usize,
}

impl Table {
    fn new(name: &str) -> Table {
        let dir = std::path::PathBuf::from(std::env::var("SWEEP_OUT").expect("SWEEP_OUT"));
        let _ = std::fs::create_dir_all(&dir);
        Table {
            path: dir.join(match std::env::var("SWEEP_SHARD") {
                Ok(k) => format!("{name}-{}.tsv", k.replace('/', "z")),
                Err(_) => format!("{name}.tsv"),
            }),
            text: "co\tvysledok\tnajdlhsia_snimka_ms\tzamrznute_ms\tdo_konca_ms\tz_toho\n".into(),
            crashes: 0,
        }
    }

    fn row(&mut self, what: &str, result: &str, c: &Cost) {
        let clean = |s: &str| s.replace(['\t', '\n'], " ");
        let line = format!(
            "{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{}",
            clean(what),
            clean(result).chars().take(200).collect::<String>(),
            c.worst,
            c.frozen,
            c.settled,
            c.spans
        );
        eprintln!("{line}");
        let _ = writeln!(self.text, "{line}");
        let _ = std::fs::write(&self.path, &self.text);
    }

    fn crash(&mut self, what: &str) {
        self.crashes += 1;
        self.row(what, "PAD", &Cost::default());
    }
}

fn views(d: &mut Desk) -> usize {
    let mut t = Table::new("pohlady");
    let c = d.settle();
    t.row("nečinnosť", "", &c);
    for (i, (id, name)) in d.views().into_iter().enumerate() {
        if !mine(i, &name) {
            continue;
        }
        let r = catch_unwind(AssertUnwindSafe(|| {
            let open = d.show(Some(id));
            let again = d.settle();
            // the pointer over the drawing, then the wheel
            let i = d.app.areas.rects.last().copied().unwrap_or(Rect::NOTHING);
            let moves = (0..12)
                .map(|k| {
                    let f = k as f32 / 12.0;
                    vec![egui::Event::PointerMoved(
                        i.min + egui::vec2(i.width() * f, i.height() * (0.3 + 0.4 * f)),
                    )]
                })
                .collect();
            let hover = d.step(moves, None);
            let zoom = d.step(
                (0..6)
                    .map(|k| {
                        vec![egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, if k < 3 { 60.0 } else { -60.0 }),
                            phase: egui::TouchPhase::Move,
                            modifiers: Default::default(),
                        }]
                    })
                    .collect(),
                None,
            );
            (open, again, hover, zoom)
        }));
        match r {
            Ok((open, again, hover, zoom)) => {
                t.row(&format!("{name} › otvorenie"), "", &open);
                t.row(&format!("{name} › v pokoji"), "", &again);
                t.row(&format!("{name} › myš"), "", &hover);
                t.row(&format!("{name} › koliesko"), "", &zoom);
            }
            Err(_) => {
                t.crash(&name);
                d.reopen();
            }
        }
    }
    t.crashes
}

fn flatten(path: &str, items: Vec<crate::ui_model::Item>, out: &mut Vec<(String, String)>) {
    use crate::ui_model::Item;
    for it in items {
        match it {
            Item::Action { id, label, .. } => out.push((format!("{path} › {label}"), id)),
            Item::Sub { label, items, .. } => flatten(&format!("{path} › {label}"), items, out),
            _ => {}
        }
    }
}

fn menu_list(app: &CreaBimApp) -> Vec<(String, String)> {
    let mut list = vec![];
    for m in [
        "CreaBIM",
        "File",
        "Edit",
        "View",
        "Create",
        "Materials",
        "Help",
    ] {
        flatten(m, app.menu_items(&format!("menu:{m}")), &mut list);
    }
    for tab in 0..crate::tooltabs::TABS.len() {
        let name = crate::tooltabs::TABS[tab];
        for e in crate::tooltabs::entries(tab) {
            match e {
                crate::tooltabs::Entry::Act { id, label, .. } => {
                    list.push((format!("{name} › {label}"), id.into()))
                }
                crate::tooltabs::Entry::Menu { key, label, .. } => {
                    flatten(&format!("{name} › {label}"), app.menu_items(key), &mut list)
                }
                _ => {}
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    // nothing asks the internet, nothing closes
    list.retain(|(_, id)| {
        !matches!(id.as_str(), "app.updates" | "app.exit") && seen.insert(id.clone())
    });
    list
}

fn menu(d: &mut Desk) -> usize {
    let mut t = Table::new("prikazy");
    let front = d.view_named(&["1. np", "1.np", "1np", "ground"]);
    for (i, (label, id)) in menu_list(&d.app).into_iter().enumerate() {
        if !mine(i, &format!("{label} [{id}]")) {
            continue;
        }
        let r = catch_unwind(AssertUnwindSafe(|| {
            d.restore();
            d.show(front);
            d.app.status.clear();
            let rev = d.app.doc.model().revision();
            eprintln!("» {label} [{id}]");
            let c = d.step(
                vec![],
                Some(&|app: &mut CreaBimApp, ctx: &egui::Context| app.run_action(ctx, &id)),
            );
            // with its window open and the mouse moving
            let p = egui::pos2(900.0, 500.0);
            let live = d.step(
                (0..5)
                    .map(|k| {
                        vec![egui::Event::PointerMoved(
                            p + egui::vec2(9.0 * k as f32, 5.0),
                        )]
                    })
                    .collect(),
                None,
            );
            let changed = d.app.doc.model().revision() != rev;
            (c, live, changed, d.app.status.clone())
        }));
        match r {
            Ok((c, live, changed, status)) => {
                t.row(
                    &format!("{label} [{id}]"),
                    &format!("{}{status}", if changed { "ZMENA " } else { "" }),
                    &c,
                );
                if live.worst > 50.0 {
                    t.row(&format!("{label} [{id}] › potom myš"), "", &live);
                }
                // its window closes with a fresh window state
                let shell = std::mem::take(&mut d.app.shell);
                let settings = shell.settings;
                if d.windows_open() {
                    d.reopen();
                } else {
                    d.app.shell.settings = settings;
                    d.app.shell.classic = true;
                }
            }
            Err(_) => {
                t.crash(&format!("{label} [{id}]"));
                d.reopen();
            }
        }
    }
    t.crashes
}

impl Desk {
    /// Is any window or menu of the app's floating over the views?
    fn windows_open(&self) -> bool {
        self.ctx.memory(|m| {
            m.areas()
                .visible_layer_ids()
                .into_iter()
                .any(|l| l.order == egui::Order::Middle)
        })
    }
}

/// Ways to use a tool: the clicks in the drawing, and Enter at the end.
fn ways(d: &Desk, plan: ElementId) -> Vec<(&'static str, Vec<DVec2>)> {
    let m = d.app.doc.model();
    let level = match m.get(plan).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => match v.kind {
            ViewKind::Plan { level, .. } => Some(level),
            _ => None,
        },
        _ => None,
    };
    let mut walls: Vec<(DVec2, DVec2)> = m
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if level.is_none_or(|l| w.level == l) => Some((w.start, w.end)),
            _ => None,
        })
        .collect();
    if walls.is_empty() {
        walls = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) => Some((w.start, w.end)),
                _ => None,
            })
            .collect();
    }
    if walls.is_empty() {
        walls.push((DVec2::ZERO, DVec2::new(10.0, 0.0)));
    }
    walls.sort_by(|a, b| b.0.distance(b.1).total_cmp(&a.0.distance(a.1)));
    let (mut lo, mut hi) = (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN));
    for (a, b) in &walls {
        lo = lo.min(*a).min(*b);
        hi = hi.max(*a).max(*b);
    }
    let o = DVec2::new(lo.x, lo.y - 7.0);
    let mid = (lo + hi) / 2.0;
    let v = |x: f64, y: f64| DVec2::new(x, y);
    let mut out = vec![
        (
            "obrys vonku",
            vec![o, o + v(5.0, 0.0), o + v(5.0, 4.0), o + v(0.0, 4.0)],
        ),
        ("dva body vonku", vec![o, o + v(4.0, 0.0)]),
        ("tri body vonku", vec![o, o + v(4.0, 0.0), o + v(4.0, 2.0)]),
        ("bod v dome", vec![mid + v(0.37, 0.41)]),
        ("dva body v dome", vec![mid, mid + v(1.2, 0.0)]),
    ];
    for (k, (a, b)) in walls.iter().take(3).enumerate() {
        let c = a.lerp(*b, 0.41);
        let n = (*b - *a).normalize_or_zero().perp();
        out.push((
            ["na stene 1", "na stene 2", "na stene 3"][k],
            vec![c, c + (*b - *a).normalize_or_zero() * 0.8 + n * 0.02],
        ));
    }
    out
}

fn tools(d: &mut Desk) -> usize {
    let mut t = Table::new("nastroje");
    let plan = d.view_named(&["1. np", "1.np", "1np", "ground"]);
    let site = d.view_named(&["situ", "site"]).or(plan);
    let roof = d.view_named(&["strech", "roof"]).or(plan);
    for (i, tool) in Tool::ALL.into_iter().enumerate() {
        if tool == Tool::Select || !mine(i, &format!("{tool:?}")) {
            continue;
        }
        let on_site = matches!(
            tool,
            Tool::Existing
                | Tool::Fence
                | Tool::Gate
                | Tool::Paving
                | Tool::Planting
                | Tool::Terrain
                | Tool::Mass
        );
        let on_roof = matches!(
            tool,
            Tool::Gutter
                | Tool::Downpipe
                | Tool::Soffit
                | Tool::RoofWindow
                | Tool::Rooflight
                | Tool::SunTunnel
                | Tool::Dormer
                | Tool::Capping
                | Tool::ChimneyFlashing
                | Tool::RoofOutlet
        );
        let Some(view) = (if on_site {
            site
        } else if on_roof {
            roof
        } else {
            plan
        }) else {
            continue;
        };
        let ways = ways(d, plan.unwrap_or(view));
        let mut made = 0;
        for (way, points) in ways {
            // two that made something tell enough
            if made >= 2 {
                break;
            }
            let what = format!("{tool:?} › {way}");
            eprintln!("… {what}");
            let r = catch_unwind(AssertUnwindSafe(|| {
                d.app.catalogue.open = false;
                d.restore();
                d.show(Some(view));
                let c = points.iter().sum::<DVec2>() / points.len() as f64;
                d.look(view, c, 45.0);
                let armed = d.step(
                    vec![],
                    Some(&move |app: &mut CreaBimApp, _: &egui::Context| app.plan.tool = tool),
                );
                let rev = d.app.doc.model().revision();
                let mut worst = armed.clone();
                let mut last;
                let mut hover = 0.0f64;
                for (k, p) in points.iter().enumerate() {
                    // on the way there
                    let to = d.at(view, *p);
                    let from = d.pointer;
                    let c = d.step(
                        (1..=6)
                            .map(|j| {
                                vec![egui::Event::PointerMoved(
                                    from + (to - from) * (j as f32 / 6.0),
                                )]
                            })
                            .collect(),
                        None,
                    );
                    hover = hover.max(c.worst);
                    d.now += 0.6;
                    last = d.step(click(to), None);
                    if last.worst > worst.worst {
                        worst = last.clone();
                        worst.spans = format!("klik {}: {}", k + 1, worst.spans);
                    }
                }
                if d.app.doc.model().revision() == rev {
                    d.now += 0.6;
                    last = d.step(key(egui::Key::Enter), None);
                    if last.worst > worst.worst {
                        worst = last.clone();
                        worst.spans = format!("Enter: {}", worst.spans);
                    }
                }
                let changed = d.app.doc.model().revision() != rev;
                let status = d.app.status.clone();
                d.step(key(egui::Key::Escape), None);
                d.step(key(egui::Key::Escape), None);
                let mut back = None;
                if changed {
                    d.app.plan.tool = Tool::Select;
                    back = Some(d.step(
                        vec![],
                        Some(&|app: &mut CreaBimApp, ctx: &egui::Context| {
                            app.run_command(ctx, Command::Undo, None)
                        }),
                    ));
                }
                (worst, hover, changed, status, back)
            }));
            match r {
                Ok((c, hover, changed, status, back)) => {
                    if changed {
                        made += 1;
                    }
                    t.row(
                        &what,
                        &format!(
                            "{} myš {hover:.0} ms; {status}",
                            if changed { "VYTVORENÉ" } else { "nič" }
                        ),
                        &c,
                    );
                    if let Some(b) = back {
                        t.row(&format!("{what} › Späť"), "", &b);
                    }
                }
                Err(_) => {
                    t.crash(&what);
                    d.reopen();
                }
            }
        }
        if made == 0 {
            t.row(&format!("{tool:?}"), "NEVYTVORILO NIČ", &Cost::default());
        }
    }
    t.crashes
}

fn edits(d: &mut Desk) -> usize {
    let mut t = Table::new("upravy");
    let plan = d.view_named(&["1. np", "1.np", "1np", "ground"]);
    // two of each kind of element
    let mut kinds: std::collections::BTreeMap<String, Vec<(ElementId, String)>> =
        Default::default();
    for e in d.app.doc.model().iter() {
        let k = format!("{:?}", e.kind);
        let k = k.split(['(', ' ', '{']).next().unwrap_or("").to_string();
        let v = kinds.entry(k).or_default();
        if v.len() < 2 {
            v.push((e.id, e.name.clone()));
        }
    }
    for (i, (kind, list)) in kinds.into_iter().enumerate() {
        if !mine(i, &kind) {
            continue;
        }
        for (id, name) in list {
            type Boxed = Box<dyn Fn(&mut CreaBimApp, &egui::Context)>;
            let acts: Vec<(&str, Boxed)> = vec![
                ("výber", Box::new(move |app, _| app.selection.only(id))),
                (
                    "posun myšou",
                    Box::new(|app, ctx| app.run_command(ctx, Command::Move, None)),
                ),
                (
                    "Späť",
                    Box::new(|app, ctx| app.run_command(ctx, Command::Undo, None)),
                ),
                (
                    "Znova",
                    Box::new(|app, ctx| app.run_command(ctx, Command::Redo, None)),
                ),
                (
                    "duplikovať",
                    Box::new(move |app, ctx| {
                        app.selection.only(id);
                        app.run_command(ctx, Command::Duplicate, None)
                    }),
                ),
                (
                    "kopírovať a vložiť",
                    Box::new(move |app, ctx| {
                        app.plan.modal = None;
                        app.selection.only(id);
                        app.run_command(ctx, Command::Copy, None);
                        app.run_command(ctx, Command::Paste, None);
                    }),
                ),
                (
                    "vymazať",
                    Box::new(move |app, ctx| {
                        app.plan.modal = None;
                        app.selection.only(id);
                        app.run_command(ctx, Command::Delete, None)
                    }),
                ),
                (
                    "Späť po vymazaní",
                    Box::new(|app, ctx| app.run_command(ctx, Command::Undo, None)),
                ),
            ];
            d.restore();
            d.show(plan);
            for (what, act) in acts {
                let label = format!("{kind} › {name} › {what}");
                let rev = d.app.doc.model().revision();
                match catch_unwind(AssertUnwindSafe(|| {
                    if what != "posun myšou" {
                        return d.step(vec![], Some(&*act));
                    }
                    // taken by the pointer over the drawing, carried, set down
                    let at = d
                        .app
                        .areas
                        .rects
                        .last()
                        .copied()
                        .unwrap_or(Rect::NOTHING)
                        .center();
                    d.step(vec![vec![egui::Event::PointerMoved(at)]], None);
                    let mut c = d.step(vec![], Some(&*act));
                    let to = |k: usize| at + egui::vec2(6.0 * k as f32, 0.0);
                    for part in [
                        click(at),
                        (1..=10)
                            .map(|k| vec![egui::Event::PointerMoved(to(k))])
                            .collect(),
                        click(to(10)),
                    ] {
                        d.now += 0.6;
                        let p = d.step(part, None);
                        c.frozen += p.frozen;
                        c.settled += p.settled;
                        if p.worst > c.worst {
                            c.worst = p.worst;
                            c.spans = p.spans;
                        }
                    }
                    d.app.plan.modal = None;
                    c
                })) {
                    Ok(c) => {
                        let ch = d.app.doc.model().revision() != rev;
                        let s = d.app.status.clone();
                        t.row(
                            &label,
                            &format!("{}{s}", if ch { "ZMENA " } else { "" }),
                            &c,
                        )
                    }
                    Err(_) => {
                        t.crash(&label);
                        d.reopen();
                        break;
                    }
                }
            }
        }
    }
    t.crashes
}

#[test]
#[ignore = "takes long; needs SWEEP_MODEL and SWEEP_OUT"]
fn speedsweep() {
    creabim_geom::prio::ui();
    // the bars' web panes need a display to be asked about (xvfb-run)
    #[cfg(target_os = "linux")]
    gtk::init().expect("a display: xvfb-run");
    let src = std::env::var("SWEEP_MODEL").expect("SWEEP_MODEL");
    let only = std::env::var("SWEEP_ONLY").unwrap_or_default();
    let on = |part: &str| only.is_empty() || only.split(',').any(|o| o == part);
    let t = Instant::now();
    let mut d = Desk::open(&src);
    eprintln!("open {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    let mut crashes = 0;
    if on("views") {
        crashes += views(&mut d);
    }
    if on("tools") {
        crashes += tools(&mut d);
    }
    if on("edits") {
        crashes += edits(&mut d);
    }
    if on("menu") {
        crashes += menu(&mut d);
    }
    eprintln!("SWEEP crashes={crashes}");
}
