//! The Fence and Gate tools (oplotenie, brána a bránka, George
//! 2026-12-25): click the fence's corners, straight or in arcs with the
//! palette of ways; pick its kind and height in the bar. A gate is put
//! into a fence by a click on it. The Properties hold everything a fence is
//! made of and its gates. What a gate offers is after Lapin BIM's gate tool
//! (MIT License, Copyright (c) 2026 Ciuntuc BIM Studio S.R.L.).

use crate::drawways::{self, Choice, PathClick, PathStep};
use crate::planview::PlanState;
use creabim_core::drawpath::DrawnPath;
use creabim_core::fence::{
    BlockWall, Fence, FenceColor, FenceFooting, FenceInfill, Gate, GateInfill, GateKind, PostKind,
    KINDS,
};
use creabim_core::{Document, Element, ElementId, ElementKind, Model, ModelError, Transaction};
use eframe::egui;
use glam::DVec2;

/// How far from a fence a click still puts a gate into it.
const REACH: f64 = 1.0;

/// What the Fence and Gate tools set next.
#[derive(Clone, Debug)]
pub struct FenceDraft {
    /// The path clicked so far.
    pub path: DrawnPath,
    /// The kind and sizes of new ones.
    pub sizes: Fence,
    /// The gate the Gate tool puts in.
    pub gate: Gate,
}

impl Default for FenceDraft {
    fn default() -> Self {
        let mut sizes = Fence::new(ElementId::new(), DrawnPath::default());
        // where there is one: see `finish`
        sizes.follow = true;
        FenceDraft {
            path: DrawnPath::default(),
            sizes,
            gate: Gate::new(DVec2::ZERO, GateKind::Wicket),
        }
    }
}

impl FenceDraft {
    /// As `f` is, but for where it stands and its gates.
    pub fn like(&mut self, f: &Fence) {
        self.sizes = Fence {
            gates: vec![],
            ..f.clone()
        };
    }

    /// The fence along `path`, on the terrain where there is any.
    pub fn make(&self, model: &Model, level: ElementId, path: DrawnPath) -> Fence {
        let bare = Fence::new(level, path);
        let mut f = Fence {
            level,
            points: bare.points,
            bulges: bare.bulges,
            closed: bare.closed,
            ..self.sizes.clone()
        };
        f.follow = f.follow && f.over_terrain(model);
        f
    }
}

/// What the next click is.
fn hint(state: &PlanState) -> &'static str {
    drawways::path_hint(&state.ways).unwrap_or("Click the fence's next corner, or type a length. Enter or the last point again finishes it, C closes it up, Backspace takes a point back.")
}

/// A click of the Fence tool.
pub fn click(
    doc: &mut Document,
    level: ElementId,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    if drawways::hold_click(doc.model(), level, p, state) {
        return Ok(());
    }
    let path = &mut state.members.fence.path;
    match drawways::path_click(path, &mut state.ways, &mut state.pending, p) {
        PathClick::Nothing => {}
        PathClick::On => state.status = Some(hint(state).into()),
        PathClick::Finish => return finish(doc, level, state, selection),
    }
    Ok(())
}

/// Make the fence along the points clicked.
fn finish(
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    let path = std::mem::take(&mut state.members.fence.path);
    state.pending = None;
    state.ways.reset();
    if path.points.len() < 2 {
        return Ok(());
    }
    let f = state.members.fence.make(doc.model(), level, path);
    state.status = Some(match f.problems(doc.model()).first() {
        Some(why) => (*why).to_string(),
        None => format!(
            "Added, {} long. Put gates in with the Gate tool.",
            crate::units::len(f.layout(doc.model()).length)
        ),
    });
    let e = Element::new("Fence", ElementKind::Fence(Box::new(f)));
    let id = e.id;
    doc.commit(Transaction::new("Draw fence").insert(e))?;
    selection.only(id);
    Ok(())
}

/// Enter, C and Backspace while one is drawn. The error to show, if any.
pub fn keys(
    ctx: &egui::Context,
    doc: &mut Document,
    level: ElementId,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Option<ModelError> {
    if state.members.fence.path.points.is_empty() || ctx.egui_wants_keyboard_input() {
        return None;
    }
    let r = match drawways::path_key(ctx)? {
        PathStep::Finish => finish(doc, level, state, selection),
        PathStep::Close if state.members.fence.path.points.len() < 3 => Ok(()),
        PathStep::Close => {
            drawways::path_close(&mut state.members.fence.path);
            finish(doc, level, state, selection)
        }
        PathStep::Back => {
            let path = &mut state.members.fence.path;
            drawways::path_back(path, &mut state.ways, &mut state.pending);
            Ok(())
        }
    };
    ctx.request_repaint();
    r.err()
}

/// The rings to draw while the pointer is at `p`: the posts and the fields
/// between them.
pub fn ghost(model: &Model, level: ElementId, state: &PlanState, p: DVec2) -> Vec<Vec<DVec2>> {
    let d = &state.members.fence;
    let Some(path) = drawways::path_to(&d.path, &state.ways, p) else {
        return vec![];
    };
    let own = d.make(model, level, path);
    if own.validate().is_err() {
        return vec![];
    }
    let lay = own.layout(model);
    let posts = lay.posts.iter().map(|p| {
        let (u, v) = (p.dir * p.along / 2.0, p.dir.perp() * p.across / 2.0);
        vec![p.at - u - v, p.at + u - v, p.at + u + v, p.at - u + v]
    });
    let fields = lay.fields.iter().map(|f| vec![f.a, f.b]);
    posts.chain(fields).collect()
}

/// The fence nearest to `p` within reach, with the bar's gate put into it.
fn with_gate(model: &Model, p: DVec2, gate: &Gate) -> Option<(ElementId, Fence)> {
    let (e, f, at, _) = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Fence(f) => {
                let (at, d) = f.on_path(p)?;
                Some((e, f, at, d))
            }
            _ => None,
        })
        .filter(|x| x.3 <= REACH)
        .min_by(|a, b| a.3.total_cmp(&b.3))?;
    let mut f = (**f).clone();
    f.gates.push(Gate { at, ..*gate });
    Some((e.id, f))
}

/// A click of the Gate tool.
pub fn click_gate(
    doc: &mut Document,
    p: DVec2,
    state: &mut PlanState,
    selection: &mut crate::selection::Selection,
) -> Result<(), ModelError> {
    let model = doc.model();
    let Some((id, f)) = with_gate(model, p, &state.members.fence.gate) else {
        state.status = Some("Click on a fence: a gate stands in one.".into());
        return Ok(());
    };
    let Some(mut e) = model.get(id).cloned() else {
        return Ok(());
    };
    let was = match &e.kind {
        ElementKind::Fence(f) => f.layout(model).unplaced,
        _ => 0,
    };
    if f.layout(model).unplaced > was {
        state.status =
            Some("There is no room for this gate here: a longer piece of fence is needed.".into());
        return Ok(());
    }
    let before = e.clone();
    e.kind = ElementKind::Fence(Box::new(f));
    doc.commit(Transaction::new("Add gate").replace(before, e))?;
    selection.only(id);
    state.status =
        Some("Gate added. Drag it by its grip; the fence's Properties hold the rest.".into());
    Ok(())
}

/// The gate a click at `p` would put in: its symbol, on the ground.
pub fn gate_ghost(model: &Model, p: DVec2, state: &PlanState) -> Option<crate::ghost::Ghost> {
    let (_, f) = with_gate(model, p, &state.members.fence.gate)?;
    let i = f.gates.len() - 1;
    let lay = f.layout(model);
    let g = lay.gates.iter().find(|g| g.gate == i)?;
    let lines = creabim_geom::fence::gate_lines(model, &f, i);
    let up = |q: DVec2, z: f64| q.extend(z);
    let mut edges: Vec<_> = lines
        .iter()
        .map(|(a, b)| (up(*a, g.ground), up(*b, g.ground)))
        .collect();
    // and the passage, as high as the gate
    edges.extend([
        (up(g.a, g.ground), up(g.a, g.top)),
        (up(g.b, g.ground), up(g.b, g.top)),
        (up(g.a, g.top), up(g.b, g.top)),
    ]);
    Some(crate::ghost::Ghost {
        parts: vec![crate::ghost::Part {
            points: vec![],
            edges,
            tris: vec![],
        }],
    })
}

/// The ways of the palette.
pub fn choices(state: &PlanState) -> Vec<Choice> {
    drawways::path_choices(state, "fence.way", "Click the fence's corners")
}

/// The bar's drop-down lists: (action, text, ticked).
pub fn menu_items(d: &FenceDraft, key: &str) -> Vec<(String, String, bool)> {
    let row = |i: usize, label: &str, on: bool| (format!("{key}:{i}"), label.to_string(), on);
    match key {
        "fence.kind" => {
            let now = d.sizes.kind().map(|k| k.key);
            KINDS
                .iter()
                .enumerate()
                .map(|(i, k)| row(i, k.label, now == Some(k.key)))
                .collect()
        }
        "fence.gate" => GateKind::ALL
            .iter()
            .enumerate()
            .map(|(i, k)| row(i, k.label(), d.gate.kind == *k))
            .collect(),
        "fence.color" => FenceColor::ALL
            .iter()
            .enumerate()
            .map(|(i, k)| row(i, k.label(), d.sizes.color == *k))
            .collect(),
        _ => vec![],
    }
}

/// A pick from the palette or from the bar's lists; false when it isn't
/// the tools'.
pub fn action(state: &mut PlanState, head: &str, arg: &str) -> bool {
    let i: Option<usize> = arg.parse().ok();
    let d = &mut state.members.fence;
    match head {
        "fence.way" => {
            if drawways::path_way(&mut state.ways, arg) {
                state.status = Some(hint(state).into());
            }
        }
        "fence.kind" => {
            if let Some(k) = i.and_then(|i| KINDS.get(i)) {
                k.apply(&mut d.sizes);
            }
        }
        "fence.gate" => {
            if let Some(k) = i.and_then(|i| GateKind::ALL.get(i)) {
                (d.gate.kind, d.gate.width) = (*k, k.width());
            }
        }
        "fence.color" => {
            if let Some(c) = i.and_then(|i| FenceColor::ALL.get(i)) {
                d.sizes.color = *c;
            }
        }
        _ => return false,
    }
    true
}

fn menu(key: &str, label: &str, value: &str, hint: &str) -> serde_json::Value {
    serde_json::json!({ "kind": "menu", "key": key, "label": label, "value": value, "hint": hint })
}

fn number(key: &str, label: &str, value: f64, hint: &str) -> serde_json::Value {
    serde_json::json!({
        "kind": "number", "key": format!("member.fence.{key}"), "label": label,
        "value": value, "unit": "m", "step": 0.05, "min": 0.1, "max": 20.0, "hint": hint,
    })
}

fn toggle(id: &str, label: &str, on: bool, icon: &str, hint: &str) -> serde_json::Value {
    serde_json::json!({
        "kind": "toggle", "id": format!("member:fence.{id}"), "label": label, "on": on,
        "icon": icon, "hint": hint,
    })
}

/// The options bar of the Fence tool.
pub fn tool_options(d: &FenceDraft) -> Vec<serde_json::Value> {
    let f = &d.sizes;
    vec![
        menu(
            "fence.kind",
            "Kind",
            f.kind().map_or("Own sizes", |k| k.label),
            "What the fence is of; every size can be changed in the Properties",
        ),
        number(
            "height",
            "Height",
            f.top(),
            "Its top over the ground; a fence all of blocks goes by whole courses",
        ),
        number("field", "Post spacing", f.field, "From the middle of a post to the next one"),
        menu("fence.color", "Colour", f.color.label(), "Of the posts, panels and gates of metal"),
        toggle(
            "terrain",
            "Follow the terrain",
            f.follow,
            "terrain",
            "Where there is terrain under it, each field stands on it, level, stepping at the posts",
        ),
    ]
}

/// The options bar of the Gate tool.
pub fn gate_options(d: &FenceDraft) -> Vec<serde_json::Value> {
    let g = &d.gate;
    vec![
        menu(
            "fence.gate",
            "Kind",
            g.kind.label(),
            "A pedestrian gate, two leaves, or a sliding one",
        ),
        number(
            "gate",
            "Passage",
            g.width,
            "The clear width between its posts",
        ),
        toggle(
            "right",
            "Opens to the other side",
            g.right,
            "flip",
            "To the right of the way the fence was drawn; else to its left",
        ),
        toggle(
            "far",
            "Hinges at the other end",
            g.far,
            "mirror-copy",
            "A sliding one: it slides to the other end",
        ),
        toggle("motor", "Motor-driven", g.motor, "zap", "It has a drive"),
    ]
}

/// A switch of the bars, without its `fence.`.
pub fn toggle_option(d: &mut FenceDraft, what: &str) {
    let v = match what {
        "terrain" => &mut d.sizes.follow,
        "right" => &mut d.gate.right,
        "far" => &mut d.gate.far,
        "motor" => &mut d.gate.motor,
        _ => return,
    };
    *v = !*v;
}

/// A number of the bars, without its `fence.`.
pub fn set_option(d: &mut FenceDraft, key: &str, v: f64) {
    match key {
        "height" => d.sizes.set_top(v.clamp(0.3, 10.0)),
        "field" => d.sizes.field = v.clamp(0.5, 20.0),
        "gate" => d.gate.width = v.clamp(0.5, 20.0),
        _ => {}
    }
}

/// Has it anything the material of the Properties is for?
pub fn takes_material(f: &Fence) -> bool {
    f.wall.is_some()
        || f.board[0] > 0.0
        || matches!(f.posts.kind, PostKind::Concrete | PostKind::Pillar)
        || matches!(
            f.infill,
            FenceInfill::Slabs { .. } | FenceInfill::Boards { .. } | FenceInfill::Pickets { .. }
        )
}

fn size(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        crate::props::fill(ui, crate::units::drag(v).range(lo..=hi)).changed()
    })
}

/// A size of a few millimetres.
fn thin(ui: &mut egui::Ui, text: &str, v: &mut f64, lo: f64, hi: f64) -> bool {
    crate::props::row(ui, text, |ui| {
        let mut mm = *v * 1000.0;
        let r = crate::props::fill(
            ui,
            egui::DragValue::new(&mut mm)
                .range(lo * 1000.0..=hi * 1000.0)
                .speed(0.1)
                .max_decimals(1)
                .suffix(" mm"),
        );
        if r.changed() {
            *v = mm / 1000.0;
        }
        r.changed()
    })
}

/// A drop-down of `all`; the one picked, if another.
fn pick<T: Copy>(
    ui: &mut egui::Ui,
    label: &str,
    now: &str,
    all: &[T],
    name: impl Fn(&T) -> &'static str,
) -> Option<T> {
    let t = crate::i18n::tr;
    let mut out = None;
    crate::props::Combo::new(label)
        .selected_text(t(now))
        .show_ui(ui, |ui| {
            for v in all {
                if ui.selectable_label(name(v) == now, t(name(v))).clicked() && name(v) != now {
                    out = Some(*v);
                }
            }
        });
    out
}

/// A fence's Properties. Returns the undo label of what changed, empty when
/// nothing did.
pub fn fields(ui: &mut egui::Ui, model: &Model, f: &mut Fence) -> &'static str {
    let t = crate::i18n::tr;
    let mut label = "";
    let all: Vec<usize> = (0..KINDS.len()).collect();
    let now = f.kind().map_or("Own sizes", |k| k.label);
    if let Some(k) = pick(ui, "Kind", now, &all, |i| KINDS[*i].label) {
        KINDS[k].apply(f);
        return "Fence kind";
    }
    let mut follow = f.follow;
    if crate::props::choice(
        ui,
        "Ground",
        &mut follow,
        &[
            (false, "Its level", "The ground is at the fence's level"),
            (
                true,
                "The terrain",
                "Each field stands on the terrain, level, stepping at the posts",
            ),
        ],
    ) {
        f.follow = follow;
        label = "Fence heights";
    }
    if !f.follow
        && size(
            ui,
            "Ground above the level",
            &mut f.base_offset,
            -100.0,
            100.0,
        )
    {
        label = "Fence heights";
    }
    let blocks_only = f.wall.is_some() && f.infill == FenceInfill::None;
    let mut top = f.top();
    if size(ui, "Height", &mut top, 0.3, 10.0) {
        f.set_top(top);
        label = "Fence height";
    }
    if size(ui, "Post spacing", &mut f.field, 0.5, 20.0) {
        label = "Fence post spacing";
    }
    if crate::props::switch(ui, &mut f.even, "Equal fields in every piece").changed() {
        label = "Fence post spacing";
    }
    if let Some(c) = pick(ui, "Colour", f.color.label(), &FenceColor::ALL, |c| {
        c.label()
    }) {
        f.color = c;
        label = "Fence colour";
    }

    crate::props::section(ui, "Posts");
    if let Some(k) = pick(ui, "Posts", f.posts.kind.label(), &PostKind::ALL, |k| {
        k.label()
    }) {
        f.posts = k.usual();
        label = "Fence posts";
    }
    let p = &mut f.posts;
    let mut posts = false;
    if p.kind == PostKind::Round {
        posts |= thin(ui, "Diameter", &mut p.along, 0.02, 0.5);
        p.across = p.along;
    } else {
        posts |= size(ui, "Size along the fence", &mut p.along, 0.02, 1.0);
        posts |= size(ui, "Size across the fence", &mut p.across, 0.02, 1.0);
    }
    posts |= size(ui, "Above the fence", &mut p.over, 0.0, 2.0);
    if p.kind != PostKind::Pillar {
        let text = match f.wall {
            Some(_) => "Set into the low wall",
            None => "Set into the ground",
        };
        posts |= size(ui, text, &mut p.embed, 0.0, 3.0);
    }
    if matches!(p.kind, PostKind::Concrete | PostKind::Tube)
        && matches!(
            f.infill,
            FenceInfill::Slabs { .. } | FenceInfill::Boards { .. }
        )
    {
        posts |= thin(ui, "Groove depth", &mut p.groove, 0.0, 0.2);
    }
    if posts {
        label = "Fence posts";
    }

    crate::props::section(ui, "Low wall of fence blocks");
    let mut has = f.wall.is_some();
    if crate::props::switch(ui, &mut has, "Wall of fence blocks").changed() {
        // as much higher or lower as the wall is
        let rise = |w: &BlockWall| w.height();
        match f.wall.take() {
            Some(w) if f.infill != FenceInfill::None => {
                f.height = (f.height - rise(&w)).max(0.5);
            }
            Some(_) => f.infill = FenceInfill::ALL[1],
            None => {
                let w = BlockWall::low();
                f.height += rise(&w);
                f.wall = Some(w);
                f.footing = FenceFooting::ALL[2];
            }
        }
        return "Fence low wall";
    }
    if let Some(w) = &mut f.wall {
        let was = w.height();
        let mut wall = crate::props::row(ui, "Courses", |ui| {
            crate::props::fill(ui, egui::DragValue::new(&mut w.courses).range(1..=50)).changed()
        });
        wall |= size(ui, "Block length", &mut w.block[0], 0.1, 1.0);
        wall |= size(ui, "Block width", &mut w.block[1], 0.05, 0.6);
        wall |= size(ui, "Block height", &mut w.block[2], 0.05, 0.5);
        wall |= size(ui, "Coping plate width", &mut w.plate[1], 0.05, 1.0);
        wall |= size(ui, "Coping plate thickness", &mut w.plate[2], 0.0, 0.3);
        if f.posts.kind == PostKind::Pillar {
            wall |= size(ui, "Pillar plate length", &mut w.pillar_plate[0], 0.1, 1.5);
            wall |= size(ui, "Pillar plate width", &mut w.pillar_plate[1], 0.1, 1.5);
            wall |= size(
                ui,
                "Pillar plate thickness",
                &mut w.pillar_plate[2],
                0.0,
                0.3,
            );
        }
        if wall {
            // what is on the wall keeps its own height
            if f.infill != FenceInfill::None {
                f.height += w.height() - was;
            }
            label = "Fence low wall";
        }
    }

    crate::props::section(ui, "Infill");
    let kinds: Vec<FenceInfill> = FenceInfill::ALL
        .into_iter()
        .filter(|i| f.wall.is_some() || *i != FenceInfill::None)
        .collect();
    if let Some(i) = pick(ui, "Infill", f.infill.label(), &kinds, |i| i.label()) {
        // from a wall all of blocks: something over it to fill
        if blocks_only {
            f.height = f.height.max(f.top() + 1.0);
        }
        f.infill = i;
        return "Fence infill";
    }
    let mut infill = false;
    match &mut f.infill {
        FenceInfill::None => {}
        FenceInfill::Slabs { height, thickness } => {
            infill |= size(ui, "Slab height", height, 0.05, 3.0);
            infill |= thin(ui, "Slab thickness", thickness, 0.01, 0.3);
        }
        FenceInfill::Panels {
            mesh,
            upright,
            level,
            ..
        } => {
            infill |= thin(ui, "Mesh width", &mut mesh[0], 0.02, 0.5);
            infill |= thin(ui, "Mesh height", &mut mesh[1], 0.02, 0.5);
            infill |= thin(ui, "Upright wires", upright, 0.001, 0.02);
            infill |= thin(ui, "Level wires", level, 0.001, 0.02);
        }
        FenceInfill::ChainLink { mesh, wire } => {
            infill |= thin(ui, "Mesh", mesh, 0.02, 0.5);
            infill |= thin(ui, "Wire", wire, 0.001, 0.02);
        }
        FenceInfill::Boards {
            width,
            thickness,
            gap,
        }
        | FenceInfill::Pickets {
            width,
            thickness,
            gap,
        } => {
            infill |= thin(ui, "Board width", width, 0.02, 1.0);
            infill |= thin(ui, "Board thickness", thickness, 0.003, 0.1);
            infill |= thin(ui, "Gap between boards", gap, 0.0, 0.5);
        }
    }
    if f.infill != FenceInfill::None {
        infill |= size(ui, "Clear under the infill", &mut f.clear, 0.0, 1.0);
        let mut board = f.board[0] > 0.0;
        if crate::props::switch(ui, &mut board, "Concrete board under it").changed() {
            // 200 × 50 mm, as with the panels of the list
            f.board = match board {
                true => [0.2, 0.05],
                false => [0.0; 2],
            };
            infill = true;
        }
        if f.board[0] > 0.0 {
            infill |= size(ui, "Board height", &mut f.board[0], 0.05, 1.0);
            infill |= thin(ui, "Thickness of the board", &mut f.board[1], 0.02, 0.2);
        }
    }
    if infill {
        label = "Fence infill";
    }

    crate::props::section(ui, "Footing");
    if let Some(k) = pick(ui, "Footing", f.footing.label(), &FenceFooting::ALL, |k| {
        k.label()
    }) {
        f.footing = k;
        return "Fence footing";
    }
    let footing = match &mut f.footing {
        FenceFooting::Pads { side, depth } => {
            size(ui, "Side", side, 0.05, 2.0) | size(ui, "Depth under the ground", depth, 0.0, 5.0)
        }
        FenceFooting::Holes { diameter, depth } => {
            size(ui, "Diameter", diameter, 0.05, 2.0)
                | size(ui, "Depth under the ground", depth, 0.0, 5.0)
        }
        FenceFooting::Strip {
            width,
            depth,
            above,
        } => {
            size(ui, "Width", width, 0.05, 2.0)
                | size(ui, "Depth under the ground", depth, 0.0, 5.0)
                | size(ui, "Out of the ground", above, 0.0, 2.0)
        }
    };
    if footing {
        label = "Fence footing";
    }

    crate::props::section(ui, "Gates");
    let mut gone = None;
    let shared = f.top();
    for (i, g) in f.gates.iter_mut().enumerate() {
        ui.push_id(("fence.gate", i), |ui| {
            if gate_fields(ui, g, shared, &mut label) {
                gone = Some(i);
            }
        });
        ui.add_space(6.0);
    }
    if let Some(i) = gone {
        f.gates.remove(i);
        return "Remove gate";
    }
    if f.posts.kind != PostKind::Pillar
        && !f.gates.is_empty()
        && size(ui, "Gate posts", &mut f.gate_post, 0.03, 0.6)
    {
        label = "Gate posts";
    }
    if crate::props::action(
        ui,
        "",
        "Add a gate",
        "In the middle of the fence's longest piece; drag it by its grip, or place one with the Gate tool",
        true,
    )
    .clicked()
    {
        let longest = f
            .path()
            .pieces()
            .into_iter()
            .max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)));
        if let Some((a, b, k)) = longest {
            let at = creabim_core::Curve::arc(a, b, k).at(0.5);
            f.gates.push(Gate::new(at, GateKind::Wicket));
            return "Add gate";
        }
    }

    let lay = f.layout(model);
    let text = [
        (t("Length"), crate::units::len(lay.length)),
        (t("Posts"), lay.posts.len().to_string()),
        (t("Fields"), lay.fields.len().to_string()),
    ]
    .map(|(a, b)| format!("{a}: {b}"))
    .join("; ");
    crate::props::note(ui, text);
    crate::props::note(
        ui,
        t("Wind on the fence and its footing are not checked here."),
    );
    for p in f.problems(model) {
        ui.colored_label(ui.visuals().warn_fg_color, t(p));
    }
    label
}

/// One gate of a fence; true when it is to go.
fn gate_fields(ui: &mut egui::Ui, g: &mut Gate, fence: f64, label: &mut &'static str) -> bool {
    if let Some(k) = pick(ui, "Gate", g.kind.label(), &GateKind::ALL, |k| k.label()) {
        // a pedestrian gate's passage is no drive's
        if (k == GateKind::Wicket) != (g.kind == GateKind::Wicket) {
            g.width = k.width();
        }
        g.kind = k;
        *label = "Gate kind";
    }
    if size(ui, "Passage", &mut g.width, 0.5, 20.0) {
        *label = "Gate passage";
    }
    let mut own = g.height.is_some();
    if crate::props::switch(ui, &mut own, "Another height than the fence").changed() {
        g.height = own.then_some(fence);
        *label = "Gate height";
    }
    if let Some(h) = &mut g.height {
        if size(ui, "Gate height", h, 0.3, 10.0) {
            *label = "Gate height";
        }
    }
    if let Some(i) = pick(ui, "Leaf", g.infill.label(), &GateInfill::ALL, |i| {
        i.label()
    }) {
        g.infill = i;
        *label = "Gate infill";
    }
    if crate::props::choice(
        ui,
        if g.kind.slides() {
            "Slides on"
        } else {
            "Opens to"
        },
        &mut g.right,
        &[
            (false, "Left", "To the left of the way the fence was drawn"),
            (true, "Right", "To the right of the way the fence was drawn"),
        ],
    ) {
        *label = "Gate side";
    }
    if g.kind != GateKind::Double
        && crate::props::choice(
            ui,
            if g.kind.slides() {
                "Slides to"
            } else {
                "Hinges"
            },
            &mut g.far,
            &[
                (false, "fence\u{4}Start", "Nearer to where the fence begins"),
                (true, "fence\u{4}End", "Nearer to where the fence ends"),
            ],
        )
    {
        *label = "Gate side";
    }
    if crate::props::switch(ui, &mut g.motor, "Motor-driven").changed() {
        *label = "Gate motor";
    }
    crate::props::action(ui, "", "Remove the gate", "", true).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::Level;

    #[test]
    fn clicks_draw_a_fence_and_put_a_gate_in() {
        let mut doc = Document::new();
        let level = Element::new(
            "L",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 3.0,
            }),
        );
        let l = level.id;
        doc.commit(Transaction::new("l").insert(level)).unwrap();
        let mut st = PlanState::default();
        let mut sel = crate::selection::Selection::default();
        let p = |x: f64, y: f64| DVec2::new(x, y);
        assert!(action(&mut st, "fence.kind", "6"));
        assert_eq!(
            menu_items(&st.members.fence, "fence.kind")
                .iter()
                .position(|i| i.2),
            Some(6)
        );
        for q in [p(0.0, 0.0), p(12.0, 0.0), p(12.0, 8.0), p(0.0, 0.0)] {
            assert!(st.pending.is_none() || !ghost(doc.model(), l, &st, q).is_empty());
            click(&mut doc, l, q, &mut st, &mut sel).unwrap();
        }
        let get = |doc: &Document, id| match &doc.model().get(id).unwrap().kind {
            ElementKind::Fence(f) => (**f).clone(),
            _ => panic!(),
        };
        let id = sel.active.unwrap();
        let f = get(&doc, id);
        assert!(f.closed && f.points.len() == 3 && f.kind().unwrap().key == "low-wall-panel");
        assert!(!f.follow, "no terrain in the model");
        assert!(action(&mut st, "fence.gate", "2"));
        assert!(gate_ghost(doc.model(), p(6.0, 0.4), &st).is_some());
        assert!(gate_ghost(doc.model(), p(8.0, 2.5), &st).is_none());
        click_gate(&mut doc, p(6.0, 0.4), &mut st, &mut sel).unwrap();
        // away from it, or with no room: none
        click_gate(&mut doc, p(6.0, 30.0), &mut st, &mut sel).unwrap();
        set_option(&mut st.members.fence, "gate", 11.0);
        click_gate(&mut doc, p(12.0, 4.0), &mut st, &mut sel).unwrap();
        let f = get(&doc, id);
        assert_eq!(f.gates.len(), 1);
        assert_eq!(
            (f.gates[0].kind, f.gates[0].width),
            (GateKind::Sliding, 4.0)
        );
        assert!(f.gates[0].at.distance(p(6.0, 0.0)) < 1e-9);
        doc.undo();
        assert!(get(&doc, id).gates.is_empty());
    }
}
