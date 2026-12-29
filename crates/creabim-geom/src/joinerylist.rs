//! The window list and the door list of Slovak practice (výpis okien,
//! výpis dverí): each kind of window or door once, with its mark, its
//! structural opening (and a door's leaf), a drawing of it at 1:100 with
//! its sizes and how it opens (STN 01 3420: a triangle's point is at the
//! hinges), how many there are on each level (doors left and right), how
//! it is made, its finish and a note.

use crate::annotation::TextLook;
use crate::paper::Anchor;
use crate::plan::{Pen, PlanItem, PlanView};
use creabim_core::headshape;
use creabim_core::joinery::{division_of, sash_symbol};
use creabim_core::sliding::SlideKind;
use creabim_core::words::tr;
use creabim_core::{ElementId, ElementKind, LeafOp, Model, Opening, OpeningKind};
use glam::DVec2;

/// One kind of window or door.
#[derive(Clone, Debug)]
pub struct Entry {
    /// The marks of those of the kind, as their tags read.
    pub mark: String,
    pub ids: Vec<ElementId>,
    /// One of them, standing for all.
    pub opening: Opening,
    /// On each level, lowest first: its name, and how many (doors:
    /// left, right; windows: all, none).
    pub counts: Vec<(String, u32, u32)>,
    pub execution: String,
    pub finish: String,
    pub note: String,
    /// A roof window's kind: its catalogue data for the drawing.
    pub roof: Option<creabim_core::roofwindow::RoofWindow>,
}

impl Entry {
    pub fn total(&self) -> (u32, u32) {
        self.counts
            .iter()
            .fold((0, 0), |a, c| (a.0 + c.1, a.1 + c.2))
    }
}

/// A leaf's way of opening without its side: "Tilt and turn".
fn op_word(op: LeafOp) -> &'static str {
    match op {
        LeafOp::Fixed => "Fixed glazing",
        LeafOp::TurnLeft | LeafOp::TurnRight => "Turning",
        LeafOp::Tilt => "Tilting",
        LeafOp::TiltTurnLeft | LeafOp::TiltTurnRight => "Tilt and turn",
        LeafOp::TopHung => "Top hung",
        LeafOp::SlideLeft | LeafOp::SlideRight => "Sliding",
        LeafOp::LiftSlideLeft | LeafOp::LiftSlideRight => "Lift and slide",
        LeafOp::DoorLeft | LeafOp::DoorRight => "Door leaf",
    }
}

/// How many leaves, in a word: "single-leaf".
fn leaves_word(n: usize) -> String {
    match n {
        0 | 1 => tr("single-leaf"),
        2 => tr("two-leaf"),
        3 => tr("three-leaf"),
        n => tr("{}-leaf").replace("{}", &n.to_string()),
    }
}

/// What a window's profiles are made of, read from its material's name
/// as PilonDesigner sorts them; plastic where the name tells nothing.
pub(crate) fn profiles(model: &Model, id: ElementId) -> &'static str {
    let (name, category) = model
        .get(id)
        .and_then(|e| creabim_core::material_of(model, e))
        .map(|(e, m)| (e.name.to_lowercase(), m.category.to_lowercase()))
        .unwrap_or_default();
    // a plastic one by its category, though its foil looks like oak
    if category == "plastic" || name.contains("pvc") || name.contains("plast") {
        return "Plastic window profiles";
    }
    let has = |w: &[&str]| w.iter().any(|w| name.contains(w));
    let wood = has(&[
        "drev", "dřev", "wood", "timber", "smrek", "dub", "oak", "pine",
    ]);
    let alu = has(&["hliník", "hlinik", "alumin", "alu"]);
    match (wood, alu) {
        (true, true) => "Timber-aluminium window profiles",
        (true, false) => "Timber window profiles",
        (false, true) => "Aluminium window profiles",
        _ => "Plastic window profiles",
    }
}

/// Whether the door `id` in its wall leads outside: no room on one side
/// of its wall, a room on the other; none where the storey has no
/// rooms to tell by, or rooms on neither side.
pub fn leads_outside(model: &Model, id: ElementId) -> Option<bool> {
    let ElementKind::Opening(o) = &model.get(id)?.kind else {
        return None;
    };
    let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
        return None;
    };
    if w.length() < 1e-6 {
        return None;
    }
    let (at, dir) = w.opening_mid(o);
    // past the wall's faces wherever its line runs in it
    let d = w.thickness + 0.25;
    let rooms: Vec<Vec<DVec2>> = model
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::Room(r) if r.level == w.level))
        .filter_map(|e| creabim_core::room::outline(model, e.id))
        .collect();
    if rooms.is_empty() {
        return None;
    }
    let roomed = |p: DVec2| rooms.iter().any(|r| creabim_core::polygon::contains(r, p));
    match (roomed(at + dir.perp() * d), roomed(at - dir.perp() * d)) {
        (true, true) => Some(false),
        (true, false) | (false, true) => Some(true),
        (false, false) => None,
    }
}

/// A length in mm as the lists write it: `1 100`.
fn mm_text(m: f64) -> String {
    crate::annotate::spaced(&format!("{:.0}", m * 1000.0))
}

/// How many fields, in a word: "two-part" (dvojdielne).
fn fields_word(n: usize) -> String {
    match n {
        0 | 1 => tr("one-part"),
        2 => tr("two-part"),
        3 => tr("three-part"),
        n => tr("{}-part").replace("{}", &n.to_string()),
    }
}

/// A field's way of opening with its code, as the editor sets it:
/// "tilt and turn (OS-L)".
fn op_phrase(op: LeafOp) -> String {
    format!("{} ({})", tr(op_word(op)).to_lowercase(), op.code())
}

/// A window's division in words, field by field as the editor has it:
/// side by side joined by "+", bands one above the other top to bottom.
fn division_words(n: &creabim_core::joinery::FrameNode) -> String {
    use creabim_core::joinery::FrameNode;
    match n {
        FrameNode::Leaf(s) => {
            let mut w = op_phrase(s.op);
            if s.panel {
                w.push_str(&format!(" {}", tr("with a solid panel")));
            }
            w
        }
        FrameNode::Split {
            across: true,
            parts,
            ..
        } => parts
            .iter()
            .map(|p| match p {
                FrameNode::Split { .. } => format!("[{}]", division_words(p)),
                _ => division_words(p),
            })
            .collect::<Vec<_>>()
            .join(" + "),
        FrameNode::Split { parts, .. } => {
            let at: Vec<&str> = match parts.len() {
                2 => vec!["top band", "bottom band"],
                3 => vec!["top band", "middle band", "bottom band"],
                _ => vec![],
            };
            parts
                .iter()
                .enumerate()
                .map(|(i, p)| match at.get(i) {
                    Some(a) => format!("{}: {}", tr(a), division_words(p)),
                    None => division_words(p),
                })
                .collect::<Vec<_>>()
                .join("; ")
        }
    }
}

/// A door leaf's glazing in words with its pane sizes, mm: "glazed with
/// one pane 500 × 1 100 mm", "without glazing".
fn leaf_glazing_words(f: &creabim_core::joinery::Field) -> String {
    use creabim_core::joinery::GlazingLayout as G;
    let Some(g) = f.sash.glazing else {
        return tr("without glazing");
    };
    let panes = g.panes(f.x0, f.x1, f.y0, f.y1);
    let size = panes
        .first()
        .map(|p| format!("{} × {} mm", mm_text(p[1] - p[0]), mm_text(p[3] - p[2])))
        .unwrap_or_default();
    let n = panes.len();
    match g.layout() {
        G::Full => tr("glazed whole"),
        G::Pane => format!("{} {size}", tr("glazed with one pane")),
        G::Stacked => format!(
            "{} {size}",
            tr("glazed with {} panes one above the other").replace("{}", &n.to_string())
        ),
        G::Strips if n <= 1 => format!("{} {size}", tr("glazed with a vertical strip")),
        G::Strips => format!(
            "{} {size}",
            tr("glazed with {} vertical strips").replace("{}", &n.to_string())
        ),
    }
}

/// A glass in words for the lists.
fn glass_words(g: Option<creabim_core::joinery::Glass>) -> String {
    g.unwrap_or_default().words(&|w| tr(w))
}

/// A door's make-up in words, exactly as the door editor has it: its
/// leaves (with their widths when two), their glazing and glass, side
/// lights and a top light with their glass (George 2026-12-16).
fn door_words(o: &Opening) -> String {
    let node = division_of(o);
    let fw = creabim_core::joinery::frame_width(o);
    let (fields, _) = node.layout_of(true, o.width, o.height, fw);
    let doors: Vec<&creabim_core::joinery::Field> =
        fields.iter().filter(|f| f.sash.op.is_door()).collect();
    let mut out: Vec<String> = vec![];
    let n = doors.len().max(1);
    let sliding = o.sliding();
    let mut leaves = leaves_word(sliding.map_or(n, |s| 1 + usize::from(s.double)));
    if let Some(s) = sliding {
        leaves.push_str(&format!(", {}", tr(s.kind.label()).to_lowercase()));
        if s.kind == SlideKind::Pocket {
            leaves.push_str(&format!(" ({})", tr(s.wall.label()).to_lowercase()));
        }
    }
    if doors.len() > 1 && sliding.is_none() {
        leaves.push_str(&format!(
            " ({} {} mm)",
            tr("leaves"),
            doors
                .iter()
                .map(|f| mm_text(f.x1 - f.x0))
                .collect::<Vec<_>>()
                .join(" + ")
        ));
    }
    out.push(leaves);
    // the leaves' glazing: once when alike
    let mut glaze: Vec<String> = vec![];
    for f in &doors {
        let mut w = leaf_glazing_words(f);
        if f.sash.glazing.is_some() {
            w.push_str(&format!(" ({})", glass_words(f.sash.glass)));
        }
        if !glaze.contains(&w) {
            glaze.push(w);
        }
    }
    out.extend(glaze);
    if doors.is_empty() || sliding.is_some() {
        return out.join(", ");
    }
    let x0 = doors.iter().map(|f| f.x0).fold(f64::MAX, f64::min);
    let x1 = doors.iter().map(|f| f.x1).fold(f64::MIN, f64::max);
    let y1 = doors.iter().map(|f| f.y1).fold(f64::MIN, f64::max);
    // a light's glass, unless the leaves' glass is the same
    let leaf_glass: Vec<_> = doors
        .iter()
        .filter(|f| f.sash.glazing.is_some())
        .map(|f| f.sash.glass.unwrap_or_default())
        .collect();
    let light = |f: &creabim_core::joinery::Field| {
        if f.sash.panel && f.sash.glazing.is_none() {
            format!(" ({})", tr("solid panel"))
        } else if leaf_glass.contains(&f.sash.glass.unwrap_or_default()) {
            String::new()
        } else {
            format!(" ({})", glass_words(f.sash.glass))
        }
    };
    let lights: Vec<&creabim_core::joinery::Field> =
        fields.iter().filter(|f| !f.sash.op.is_door()).collect();
    let left: Vec<_> = lights
        .iter()
        .filter(|f| f.x1 <= x0 + 1e-6 && f.y0 < y1 - 1e-6)
        .collect();
    let right: Vec<_> = lights
        .iter()
        .filter(|f| f.x0 >= x1 - 1e-6 && f.y0 < y1 - 1e-6)
        .collect();
    let top: Vec<_> = lights.iter().filter(|f| f.y0 >= y1 - 1e-6).collect();
    let width = |f: &creabim_core::joinery::Field| mm_text(f.x1 - f.x0);
    match (left.first(), right.first()) {
        (Some(l), Some(r)) => out.push(format!(
            "{} {} + {} mm{}",
            tr("with side lights on both sides"),
            width(l),
            width(r),
            light(l)
        )),
        (Some(l), None) => out.push(format!(
            "{} {} mm{}",
            tr("with a side light on the left"),
            width(l),
            light(l)
        )),
        (None, Some(r)) => out.push(format!(
            "{} {} mm{}",
            tr("with a side light on the right"),
            width(r),
            light(r)
        )),
        _ => {}
    }
    if let Some(t) = top.first() {
        out.push(format!(
            "{} {} mm{}",
            tr("with a top light"),
            mm_text(t.y1 - t.y0),
            light(t)
        ));
    }
    out.join(", ")
}

/// The finish of a window's or door's frame as the lists write it (its
/// own words, else its material), empty where the model names none.
pub(crate) fn finish_words(model: &Model, id: ElementId, o: &Opening) -> String {
    let own = o
        .texts
        .as_ref()
        .map(|t| t.finish.trim())
        .unwrap_or_default();
    if !own.is_empty() {
        return own.to_string();
    }
    model
        .get(id)
        .and_then(|e| creabim_core::material_of(model, e))
        .map(|(m, _)| tr(&m.name))
        .unwrap_or_default()
}

/// The finish of a roof window, as the lists write it.
pub(crate) fn roof_finish_words(
    model: &Model,
    id: ElementId,
    w: &creabim_core::roofwindow::RoofWindow,
) -> String {
    roof_told(model, id, w).1
}

/// The note of a sliding door: its lining, the passage it leaves and its
/// pocket's depth. Its leaf and its rough opening stand in the sizes.
fn slide_note(
    d: &creabim_core::joinery::DoorSpec,
    s: &creabim_core::sliding::SlidingDoor,
) -> String {
    let (w, h) = (d.nom_width, d.nom_height);
    // no thousands' gap: a line would break in it
    let size = |(a, b): (f64, f64)| format!("{:.0} × {:.0} mm", a * 1000.0, b * 1000.0);
    let mut out = vec![];
    if s.kind == SlideKind::Pocket {
        out.push(tr(creabim_core::joinery::DoorFrame::Lining.label()));
    } else {
        out.push(tr(d.frame.label()));
    }
    out.push(format!("{} {}", tr("clear passage"), size((w, h))));
    if s.kind == SlideKind::Pocket {
        out.push(format!("{} {} mm", tr("case depth"), mm_text(s.case)));
    }
    out.join(", ")
}

/// What the list says of `o` where its own texts say nothing, worded
/// as PilonDesigner's list and the lists of Slovak practice: how it is
/// made and opens, exactly as its editor divides it (George 2026-12-16),
/// its finish (its material), and a note (a window's glazing and outer
/// sill, a door's frame).
fn told(model: &Model, id: ElementId, o: &Opening) -> (String, String, String) {
    let own = o.texts.clone().unwrap_or_default();
    let node = division_of(o);
    let leaves = node.leaves();
    // how it ends at the top, where that is not level
    let shaped = o
        .head_words(&|w| tr(w))
        .map(|w| format!(", {}: {w}", tr("Head shape").to_lowercase()))
        .unwrap_or_default();
    let execution = if !own.execution.is_empty() {
        own.execution
    } else if let Some(g) = o.garage.filter(|_| o.is_garage()) {
        g.words(o.width, o.height, &|w| tr(w))
    } else if o.kind == OpeningKind::Door {
        let plastic = model
            .get(id)
            .and_then(|e| creabim_core::material_of(model, e))
            .is_some_and(|(_, m)| m.category.eq_ignore_ascii_case("plastic"));
        let mut s = match &o.door {
            _ if plastic => tr("Plastic door"),
            Some(d) => tr(match d.leaf {
                creabim_core::joinery::DoorMaterial::Timber => "Timber door",
                creabim_core::joinery::DoorMaterial::Steel => "Steel door",
                creabim_core::joinery::DoorMaterial::Aluminium => "Aluminium door",
                creabim_core::joinery::DoorMaterial::Plastic => "Plastic door",
            }),
            None => tr("Door"),
        };
        if let Some(out) = leads_outside(model, id) {
            s.push_str(&format!(
                ", {}",
                tr(if out { "external" } else { "internal" })
            ));
        }
        s.push_str(&format!(", {}", door_words(o)));
        s.push_str(&format!(
            ", {}",
            tr(if o.threshold {
                "with a threshold"
            } else {
                "without a threshold"
            })
        ));
        if let Some(f) = o.door.as_ref().and_then(|d| d.fire.as_ref()) {
            s.push_str(&format!(", {} {}", tr("fire door"), f.label()));
        }
        s.push_str(&shaped);
        s
    } else {
        let fields = leaves.len();
        let moving = leaves.iter().filter(|l| l.op != LeafOp::Fixed).count();
        let head = if moving == 0 {
            fields_word(fields)
        } else if moving == fields {
            leaves_word(moving)
        } else {
            format!("{}, {}", fields_word(fields), leaves_word(moving))
        };
        format!(
            "{}, {}: {}{shaped}",
            tr(profiles(model, id)),
            head,
            division_words(&node)
        )
    };
    let finish = finish_words(model, id, o);
    let note = if !own.note.is_empty() {
        own.note
    } else if let Some(g) = o.garage.filter(|_| o.is_garage()) {
        // the room to leave for it in the building
        g.room_words(o.width, o.height, &|w| tr(w))
    } else if o.kind == OpeningKind::Door {
        o.door
            .as_ref()
            .map(|d| match o.sliding() {
                Some(s) => slide_note(d, s),
                None => tr(d.frame.label()),
            })
            .unwrap_or_default()
    } else {
        // the glazing as the editor sets it (PilonDesigner's list writes
        // triple glazing where none is set), and the outer sill by its
        // mark in the list of sheet-metal work
        let mut glasses: Vec<String> = vec![];
        for l in leaves.iter().filter(|l| l.has_glass()) {
            let w = match l.glass {
                Some(g) => {
                    let w = g.words(&|w| tr(w));
                    let mut c = w.chars();
                    c.next()
                        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                        .unwrap_or_default()
                }
                None => tr("Insulating triple glazing"),
            };
            if !glasses.contains(&w) {
                glasses.push(w);
            }
        }
        if glasses.is_empty() {
            glasses.push(tr("Insulating triple glazing"));
        }
        let mut s = glasses.join("; ");
        if let Some(k) = creabim_core::joinery::outer_sill_of(model, id) {
            s.push_str(&format!(
                ", {} {}/{}",
                tr("outer sill"),
                creabim_core::joinery::SILL_LETTER,
                k.number
            ));
        }
        s
    };
    (execution, finish, note)
}

/// A roof window as an opening of its frame's size, for the list's
/// columns that read one.
fn roof_opening(w: &creabim_core::roofwindow::RoofWindow) -> Opening {
    Opening {
        niche_depth: None,
        head: None,
        garage: None,
        host: ElementId::NIL,
        kind: OpeningKind::Window,
        offset: 0.0,
        sill: 0.0,
        width: w.nominal().0,
        height: w.nominal().1,
        material: w.material,
        frame: Default::default(),
        flip_hand: false,
        flip_facing: false,
        no_outer_sill: true,
        no_inner_sill: true,
        threshold: false,
        threshold_material: None,
        penetration: None,
        setback: None,
        reveal: None,
        division: None,
        door: None,
        texts: w.texts.clone(),
        performance: Some(w.performance()),
    }
}

/// What the list says of a roof window: its kind by opening and
/// material, its finish and cladding, its glazing and flashing; no maker
/// (George 2026-12-16).
fn roof_told(
    model: &Model,
    id: ElementId,
    w: &creabim_core::roofwindow::RoofWindow,
) -> (String, String, String) {
    use creabim_core::roofwindow as rw;
    let own = w.texts.clone().unwrap_or_default();
    let execution = if own.execution.is_empty() {
        rw::execution(w, tr)
    } else {
        own.execution
    };
    let finish = if !own.finish.is_empty() {
        own.finish
    } else {
        let mut s = model
            .get(id)
            .and_then(|e| creabim_core::material_of(model, e))
            .map(|(m, _)| tr(&m.name))
            .unwrap_or_else(|| {
                w.series()
                    .map(|s| {
                        let t = tr(s.finish.label());
                        let mut c = t.chars();
                        c.next()
                            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                            .unwrap_or_default()
                    })
                    .unwrap_or_default()
            });
        if let Some(c) = w
            .series()
            .map(|s| s.cladding.clone())
            .filter(|c| !c.is_empty())
        {
            s.push_str(&format!(", {} {c}", tr("aluminium cladding")));
        }
        s
    };
    let note = if !own.note.is_empty() {
        own.note
    } else {
        let mut s = rw::glazing_words(w, tr);
        let rest = rw::note_words(model, w, tr);
        if !rest.is_empty() {
            s.push_str(&format!("; {rest}"));
        }
        s
    };
    (execution, finish, note)
}

/// The kinds of windows or doors of the model: those alike in size,
/// division, joinery, material and texts are one kind.
pub fn entries(model: &Model, kind: OpeningKind) -> Vec<Entry> {
    let marks = creabim_core::marks(model);
    let mut levels: Vec<(ElementId, f64, String)> = model
        .levels()
        .map(|(e, l)| (e.id, l.elevation, e.name.clone()))
        .collect();
    levels.sort_by(|a, b| a.1.total_cmp(&b.1));
    // the kind's key, its row, and where its pieces stand (level, left)
    type Kind = (String, Entry, Vec<(ElementId, bool)>);
    let mut out: Vec<Kind> = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if o.kind != kind {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        let key = creabim_core::joinery::kind_key(o);
        let mut plain = o.clone();
        plain.host = ElementId::NIL;
        plain.offset = 0.0;
        let left = crate::annotate::door_hand(model, e.id) != Some("P");
        let i = match out.iter().position(|x| x.0 == key) {
            Some(i) => i,
            None => {
                let (execution, finish, note) = told(model, e.id, o);
                out.push((
                    key,
                    Entry {
                        mark: String::new(),
                        ids: vec![],
                        opening: plain,
                        counts: vec![],
                        execution,
                        finish,
                        note,
                        roof: None,
                    },
                    vec![],
                ));
                out.len() - 1
            }
        };
        out[i].1.ids.push(e.id);
        out[i].2.push((w.level, left));
    }
    // roof windows in the window list, numbered with the windows (George
    // 2026-12-16): each kind once, counted on the storey under them
    if kind == OpeningKind::Window {
        for e in model.iter() {
            let ElementKind::RoofWindow(w) = &e.kind else {
                continue;
            };
            let key = creabim_core::roofwindow::kind_key(w);
            let storey = creabim_core::roofwindow::place(model, w)
                .and_then(|p| {
                    creabim_core::roofwindow::floor_under(model, p.plane(p.point(p.s0, 0.0)))
                })
                .map_or(w.level, |(l, _)| l);
            let i = match out.iter().position(|x| x.0 == key) {
                Some(i) => i,
                None => {
                    let (execution, finish, note) = roof_told(model, e.id, w);
                    out.push((
                        key,
                        Entry {
                            mark: String::new(),
                            ids: vec![],
                            opening: roof_opening(w),
                            counts: vec![],
                            execution,
                            finish,
                            note,
                            roof: Some(w.clone()),
                        },
                        vec![],
                    ));
                    out.len() - 1
                }
            };
            out[i].1.ids.push(e.id);
            out[i].2.push((storey, true));
        }
    }
    let mut entries: Vec<Entry> = out
        .into_iter()
        .map(|(_, mut en, at)| {
            let mut ms: Vec<String> = en
                .ids
                .iter()
                .filter_map(|id| marks.get(id).cloned())
                .collect();
            ms.sort();
            ms.dedup();
            en.mark = ms.join(", ");
            for (lid, _, name) in &levels {
                let l = at.iter().filter(|x| x.0 == *lid && x.1).count() as u32;
                let r = at.iter().filter(|x| x.0 == *lid && !x.1).count() as u32;
                if l + r > 0 {
                    en.counts.push(if kind == OpeningKind::Door {
                        (name.clone(), l, r)
                    } else {
                        (name.clone(), l + r, 0)
                    });
                }
            }
            en
        })
        .collect();
    entries.sort_by(|a, b| a.mark.cmp(&b.mark));
    entries
}

/// The list's columns, each by its heading (the key its width set on the
/// sheet is kept under) and its own width, paper mm: mark, sizes,
/// drawing, level, the pieces (doors: left and right), make, finish,
/// note.
pub fn columns(kind: OpeningKind) -> Vec<(&'static str, f64)> {
    // as wide together as an A4 standing up takes inside its frame
    // ([`LIST_WIDTH`]), in the shares of ASR_008
    let mut c = vec![
        ("Mark", 10.0),
        ("Structural opening", 23.0),
        ("Schematic drawing", 43.0),
        ("Level", 8.0),
    ];
    if kind == OpeningKind::Door {
        c.push(("Left hand", 6.0));
        c.push(("Right hand", 6.0));
        c.extend([("Execution", 26.0), ("Finish", 25.0), ("Note", 27.0)]);
    } else {
        c.push(("Number of pieces", 10.0));
        c.extend([("Execution", 27.0), ("Finish", 26.0), ("Note", 27.0)]);
    }
    c
}

/// The sheets of lists of windows and doors not yet on an A4 standing
/// up, turned to one, the list moved to its top left corner (George
/// 2026-11-23); none when every list sheet is.
pub fn portrait_sheets(model: &Model) -> Option<creabim_core::Transaction> {
    let list = |v: ElementId| match model.get(v).map(|e| &e.kind) {
        Some(ElementKind::View(x)) => matches!(
            x.kind,
            creabim_core::ViewKind::Schedule { category, .. } if category.joinery_list().is_some()
        ),
        _ => false,
    };
    let mut m = model.clone();
    let mut tx = creabim_core::Transaction::new("Lists on A4 standing up");
    let mut any = false;
    for e in model.iter() {
        let ElementKind::Sheet(sh) = &e.kind else {
            continue;
        };
        if (sh.width - 210.0).abs() < 0.5 && (sh.height - 297.0).abs() < 0.5 {
            continue;
        }
        let vps: Vec<&creabim_core::Element> = model
            .iter()
            .filter(|v| matches!(&v.kind, ElementKind::Viewport(vp) if vp.sheet == e.id))
            .collect();
        let [vp] = vps.as_slice() else {
            continue;
        };
        let ElementKind::Viewport(p) = &vp.kind else {
            continue;
        };
        if !list(p.view) {
            continue;
        }
        let mut turned = e.clone();
        if let ElementKind::Sheet(t) = &mut turned.kind {
            t.width = 210.0;
            t.height = 297.0;
        }
        let one = creabim_core::Transaction::new("one").replace(e.clone(), turned.clone());
        if one.apply(&mut m).is_err() {
            continue;
        }
        let mut moved = (*vp).clone();
        if let ElementKind::Viewport(q) = &mut moved.kind {
            let fresh = crate::sheet::new_viewport(
                &m,
                e.id,
                p.view,
                crate::sheet::top_left_spot(&m, e.id, p.view),
            );
            q.center = fresh.center;
            q.target = fresh.target;
            q.crop = None;
        }
        tx = tx.replace(e.clone(), turned).replace((*vp).clone(), moved);
        any = true;
    }
    // a list longer than its A4: page by page, each on a sheet of its own
    // after the first's (Okná 1, Okná 2)
    for (kind, category) in [
        (
            OpeningKind::Window,
            creabim_core::ScheduleCategory::WindowList,
        ),
        (OpeningKind::Door, creabim_core::ScheduleCategory::DoorList),
    ] {
        let n = pages(&m, kind).len() as u32;
        if n < 2 {
            continue;
        }
        let views: Vec<creabim_core::Element> = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::View(v)
                if matches!(v.kind, creabim_core::ViewKind::Schedule { category: c, .. } if c == category)))
            .cloned()
            .collect();
        let page_of = |e: &creabim_core::Element| match &e.kind {
            ElementKind::View(v) => v.page,
            _ => None,
        };
        let sheet_of = |m: &Model, view: ElementId| {
            m.iter().find_map(|e| match &e.kind {
                ElementKind::Viewport(vp) if vp.view == view => {
                    m.get(vp.sheet).cloned().map(|s| (s, e.clone()))
                }
                _ => None,
            })
        };
        // the first page: the whole list's view, or page 1
        let Some(first) = views
            .iter()
            .find(|e| page_of(e) == Some(1))
            .or_else(|| views.iter().find(|e| page_of(e).is_none()))
            .cloned()
        else {
            continue;
        };
        let Some((sheet1, _)) = sheet_of(&m, first.id) else {
            continue;
        };
        let base = first
            .name
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end()
            .to_string();
        let mut step = creabim_core::Transaction::new("Lists page by page");
        if page_of(&first).is_none() {
            let title = format!("{base} 1");
            let mut v1 = first.clone();
            v1.name = title.clone();
            if let ElementKind::View(v) = &mut v1.kind {
                v.page = Some(1);
            }
            let mut s1 = sheet1.clone();
            s1.name = title;
            step = step.replace(first.clone(), v1).replace(sheet1.clone(), s1);
        }
        let number = match &sheet1.kind {
            ElementKind::Sheet(s) => s.number.clone(),
            _ => continue,
        };
        let mut added = vec![];
        for page in 2..=n {
            if views.iter().any(|e| page_of(e) == Some(page)) {
                continue;
            }
            let title = format!("{base} {page}");
            let mut v = creabim_core::View::schedule(category);
            v.page = Some(page);
            if let ElementKind::View(f) = &first.kind {
                v.column_widths = f.column_widths.clone();
            }
            let view = creabim_core::Element::new(title.clone(), ElementKind::View(v));
            let mut sh = creabim_core::Element::new(
                title,
                ElementKind::Sheet(portrait_a4(format!("{number}_{page}"))),
            );
            if let (ElementKind::Sheet(t), ElementKind::Sheet(f)) = (&mut sh.kind, &sheet1.kind) {
                t.fields = f.fields.clone();
                t.template = f.template;
            }
            added.push((view.id, sh.id));
            step = step.insert(view).insert(sh);
        }
        if step.ops.is_empty() || step.clone().apply(&mut m).is_err() {
            continue;
        }
        let mut places = creabim_core::Transaction::new("Lists page by page");
        for (view, sheet) in added {
            let at = crate::sheet::top_left_spot(&m, sheet, view);
            let vp = crate::sheet::new_viewport(&m, sheet, view, at);
            places = places.insert(creabim_core::Element::new(
                "Viewport",
                ElementKind::Viewport(vp),
            ));
        }
        // the first page set again in its corner, shorter now
        if let Some((s1, vp1)) = sheet_of(&m, first.id) {
            let mut moved = vp1.clone();
            if let ElementKind::Viewport(q) = &mut moved.kind {
                let fresh = crate::sheet::new_viewport(
                    &m,
                    s1.id,
                    first.id,
                    crate::sheet::top_left_spot(&m, s1.id, first.id),
                );
                q.center = fresh.center;
                q.target = fresh.target;
                q.crop = None;
            }
            places = places.replace(vp1, moved);
        }
        if places.clone().apply(&mut m).is_err() {
            continue;
        }
        tx.ops.extend(step.ops);
        tx.ops.extend(places.ops);
        any = true;
    }
    any.then_some(tx)
}

/// How wide a list of windows or doors is at most, mm: an A4 standing
/// up inside its frame (binding 20 mm, margin 10 mm), the list set in
/// from it on both sides.
pub const LIST_WIDTH: f64 = 210.0 - 20.0 - 10.0 - 2.0 * 3.0;

/// The sheet a list of windows or doors goes on: an A4 standing up
/// (ASR_008, George 2026-11-23).
pub fn portrait_a4(number: String) -> creabim_core::Sheet {
    let mut s = creabim_core::Sheet::a(number, "A4");
    s.width = 210.0;
    s.height = 297.0;
    s
}

/// The widths of `view`'s columns: those dragged on the sheet over the
/// columns' own.
pub fn widths(model: &Model, view: ElementId, kind: OpeningKind) -> Vec<f64> {
    let set = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => Some(&v.column_widths),
        _ => None,
    };
    let ws: Vec<f64> = columns(kind)
        .iter()
        .map(|(t, w)| {
            set.and_then(|s| s.get(*t))
                .map_or(*w, |w| w.max(crate::schedule::MIN_COLUMN))
        })
        .collect();
    // no wider than its A4: columns dragged wider all give some back
    let total: f64 = ws.iter().sum();
    if total > LIST_WIDTH + 1e-6 {
        let k = LIST_WIDTH / total;
        return ws.into_iter().map(|w| w * k).collect();
    }
    ws
}

/// The lines between `view`'s columns a drag on the sheet moves: each
/// column's heading, where it ends and its width; none for a view not
/// a window or door list.
pub fn column_edges(model: &Model, view: ElementId) -> Option<Vec<(String, f64, f64)>> {
    let Some(ElementKind::View(v)) = model.get(view).map(|e| &e.kind) else {
        return None;
    };
    let creabim_core::ViewKind::Schedule { category, .. } = v.kind else {
        return None;
    };
    let kind = category.joinery_list()?;
    let mut x = 0.0;
    Some(
        columns(kind)
            .iter()
            .zip(widths(model, view, kind))
            .map(|((t, _), w)| {
                x += w;
                (t.to_string(), x, w)
            })
            .collect(),
    )
}

const HEAD: f64 = 16.0;
const TITLE: f64 = 10.0;
const TEXT: f64 = 2.2;
const LINE: f64 = 3.3;
/// Paper mm to a metre of the drawings: 1:100, smaller where the
/// drawing's column is too narrow for the widest.
const K: f64 = 10.0;
const MIN_ROW: f64 = 30.0;
/// The height of the row of totals, paper mm.
const TOTAL_ROW: f64 = 9.0;

fn num(model: &Model, v: f64) -> String {
    creabim_core::write_number(model, creabim_core::NumberKind::Dimensions, None, v)
}

/// `text` broken into lines no wider than `width`, at its spaces.
pub fn wrap(text: &str, width: f64, size: f64) -> Vec<String> {
    let mut lines = vec![];
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let trial = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && crate::paper::text_width(&trial, size) > width {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = trial;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

struct Pencil<'a> {
    items: &'a mut Vec<PlanItem>,
    id: ElementId,
}

impl Pencil<'_> {
    fn line(&mut self, a: DVec2, b: DVec2, pen: Pen) {
        self.items.push(PlanItem::Line {
            id: self.id,
            pen,
            a,
            b,
        });
    }

    fn rect(&mut self, lo: DVec2, hi: DVec2, pen: Pen) {
        let c = [lo, DVec2::new(hi.x, lo.y), hi, DVec2::new(lo.x, hi.y)];
        for i in 0..4 {
            self.line(c[i], c[(i + 1) % 4], pen);
        }
    }

    fn outline(&mut self, c: &[DVec2], pen: Pen) {
        for (i, &a) in c.iter().enumerate() {
            self.line(a, c[(i + 1) % c.len()], pen);
        }
    }

    fn text(&mut self, at: DVec2, text: &str, size: f64, align: Anchor, bold: bool) {
        self.items.push(PlanItem::Text {
            id: self.id,
            at,
            text: text.to_string(),
            size,
            align,
            mm: 1.0,
            rgb: None,
            bold,
        });
    }

    /// Text reading upwards, its lines centred on `at`.
    fn vtext(&mut self, at: DVec2, text: &str, size: f64, bold: bool) {
        self.items.push(PlanItem::Annotation {
            id: self.id,
            item: Box::new(crate::annotation::Annotation {
                shape: crate::annotation::Shape::Along {
                    at,
                    angle: std::f64::consts::FRAC_PI_2,
                },
                text: text.to_string(),
                look: TextLook {
                    size,
                    bold,
                    ..TextLook::default()
                },
                mm: 1.0,
            }),
        });
    }

    /// Lines of text centred in a cell from `x` `w` wide, from `top`.
    fn block(&mut self, x: f64, w: f64, top: f64, text: &str) {
        for (i, l) in wrap(text, w - 3.0, TEXT).iter().enumerate() {
            self.text(
                DVec2::new(x + w / 2.0, top - 3.0 - i as f64 * LINE),
                l,
                TEXT,
                Anchor::Middle,
                false,
            );
        }
    }

    fn dim(&mut self, a: DVec2, b: DVec2, offset: f64, text: String) {
        self.items.push(PlanItem::Dimension {
            id: self.id,
            a,
            b,
            offset,
            text,
            look: TextLook {
                size: 2.0,
                end_size: 1.6,
                ..TextLook::default()
            },
            witness: None,
            breaks: vec![],
            below: None,
            place: Default::default(),
        });
    }
}

/// A sliding door's leaves in its drawing, within the passage from `x0`
/// to `x1` and up to `top`: their panes, an arrow the way each goes and
/// the bar it is pulled by.
fn slide_scheme(
    p: &mut Pencil,
    o: &Opening,
    s: &creabim_core::sliding::SlidingDoor,
    [x0, x1, top]: [f64; 3],
    pt: &dyn Fn(f64, f64) -> DVec2,
) {
    let mid = (x0 + x1) / 2.0;
    let leaves = if s.double {
        p.line(pt(mid, 0.0), pt(mid, top), Pen::Cut);
        vec![(x0, mid, -1.0), (mid, x1, 1.0)]
    } else {
        vec![(x0, x1, -1.0)]
    };
    let glazing = (division_of(o).leaves().into_iter())
        .find(|l| l.op.is_door())
        .and_then(|l| l.glazing);
    for (a, b, dir) in leaves {
        for q in glazing.map(|g| g.panes(a, b, 0.0, top)).unwrap_or_default() {
            p.rect(pt(q[0], q[2]), pt(q[1], q[3]), Pen::Symbol);
        }
        let (m, run, y) = ((a + b) / 2.0, (b - a) * 0.25 * dir, 1.2);
        p.line(pt(m - run, y), pt(m + run, y), Pen::Hidden);
        for up in [-0.04, 0.04] {
            p.line(
                pt(m + run, y),
                pt(m + run - dir * 0.06, y + up),
                Pen::Hidden,
            );
        }
        let hx = if dir < 0.0 { b - 0.07 } else { a + 0.07 };
        p.line(pt(hx, 0.95), pt(hx, 1.05), Pen::Cut);
    }
}

/// The drawing of one window or door, seen from outside, its bottom
/// left corner at `at`; with its sizes under it and on its right.
fn scheme(p: &mut Pencil, model: &Model, o: &Opening, at: DVec2, k: f64) {
    let (w, h) = (o.width, o.height);
    let pt = |x: f64, y: f64| at + DVec2::new(x, y) * k;
    if let Some(g) = o.garage.filter(|_| o.is_garage()) {
        let f = o.frame.fitted(w, h, 1.0);
        let fit = creabim_core::garage::Fit {
            g,
            w,
            h,
            fw: f.width,
            hd: f.depth / 2.0,
            // from outside, what is on the left inside is on the right
            left_high: true,
        };
        for (i, (r, edge)) in fit.front().into_iter().enumerate() {
            let pen = match (i, edge) {
                (0, _) => Pen::Cut,
                (_, true) => Pen::Symbol,
                _ => Pen::Fine,
            };
            let (a, b) = (pt(r[0], r[2]), pt(r[1], r[3]));
            if r[1] - r[0] > 1e-6 && r[3] - r[2] > 1e-6 {
                p.rect(a, b, pen);
            } else {
                p.line(a, b, pen);
            }
        }
        p.dim(pt(0.0, 0.0), pt(w, 0.0), -4.0, num(model, w));
        p.dim(pt(w, 0.0), pt(w, h), -4.5, num(model, h));
        return;
    }
    let door = o.kind == OpeningKind::Door;
    // with a shaped head all of it is cut to the opening's outline, and
    // what is in the frame to the frame's inside
    let shape = o.profile().map(|q| q.outline());
    // a door as joinery: its leaf in its frame
    let sliding = o.sliding();
    let spec = (o.door.as_ref()).filter(|_| door && (o.division.is_none() || sliding.is_some()));
    let (jamb, head) = spec.map_or((0.0, 0.0), |d| d.members(w, h));
    let fw = match (&o.door, door) {
        (Some(d), true) => d.members(w, h).0,
        _ => o.frame.fitted(w, h, 1.0).width,
    };
    let inside = shape.as_ref().map(|s| headshape::inset(s, fw, door));
    // a rectangle of the drawing within a shape
    let part = |p: &mut Pencil, within: &Option<Vec<DVec2>>, r: [f64; 4], pen: Pen| match within {
        None => p.rect(pt(r[0], r[2]), pt(r[1], r[3]), pen),
        Some(s) => {
            let c: Vec<DVec2> = headshape::clipped(s, r[0], r[1], r[2], r[3])
                .iter()
                .map(|q| pt(q.x, q.y))
                .collect();
            p.outline(&c, pen);
        }
    };
    let mut xs = vec![0.0, w];
    let mut ys: Vec<f64> = vec![];
    if let Some(d) = spec {
        // the opening lightly, the leaf in it with its handle
        part(p, &shape, [0.0, w, 0.0, h], Pen::Fine);
        part(p, &inside, [jamb, w - jamb, 0.0, h - head], Pen::Cut);
        if let Some(s) = sliding {
            slide_scheme(p, o, s, [jamb, w - jamb, h - head], &pt);
        } else {
            let hx = w - jamb - 0.07;
            p.line(pt(hx, 1.0), pt(hx - 0.12, 1.0), Pen::Cut);
            p.line(pt(hx, 0.95), pt(hx, 1.05), Pen::Cut);
        }
        xs = vec![0.0, jamb, w - jamb, w];
        let _ = d;
    } else {
        part(p, &shape, [0.0, w, 0.0, h], Pen::Cut);
        let node = division_of(o);
        let (fields, bars) = node.layout_of(door, w, h, fw);
        for b in &bars {
            part(p, &inside, [b.x0, b.x1, b.y0, b.y1], Pen::Symbol);
        }
        let bottom = fields.iter().map(|f| f.y0).fold(f64::MAX, f64::min);
        for f in &fields {
            let op = f.sash.op;
            let sw = if op == LeafOp::Fixed || op.is_door() {
                0.0
            } else {
                (fw * 0.75)
                    .min((f.x1 - f.x0) / 4.0)
                    .min((f.y1 - f.y0) / 4.0)
            };
            part(p, &inside, [f.x0, f.x1, f.y0, f.y1], Pen::Symbol);
            // the inside of its sash
            let glass = inside.as_ref().map(|s| {
                headshape::inset(&headshape::clipped(s, f.x0, f.x1, f.y0, f.y1), sw, false)
            });
            if sw > 0.0 {
                part(
                    p,
                    &glass,
                    [f.x0 + sw, f.x1 - sw, f.y0 + sw, f.y1 - sw],
                    Pen::Symbol,
                );
            }
            let within = |a: [f64; 4]| {
                let (a, b) = (DVec2::new(a[0], a[1]), DVec2::new(a[2], a[3]));
                match &glass {
                    None => Some((a, b)),
                    Some(s) => headshape::cut_line(s, a, b),
                }
            };
            // the pane set into a leaf or a panel
            let panes = f
                .sash
                .glazing
                .filter(|_| op.is_door() || f.sash.panel)
                .map(|g| g.panes(f.x0 + sw, f.x1 - sw, f.y0 + sw, f.y1 - sw))
                .unwrap_or_default();
            for q in &panes {
                part(p, &glass, *q, Pen::Symbol);
            }
            if panes.is_empty() && f.sash.panel {
                if let Some((a, b)) = within([f.x0 + sw, f.y0 + sw, f.x1 - sw, f.y1 - sw]) {
                    p.line(pt(a.x, a.y), pt(b.x, b.y), Pen::Fine);
                }
            }
            // how it opens, dashed
            for (a, b) in sash_symbol(f, sw).into_iter().filter_map(within) {
                p.line(pt(a.x, a.y), pt(b.x, b.y), Pen::Hidden);
            }
            // the handle, on the stile away from the hinges
            if let Some(left) = op.hinged_left().or(op.slides_left()) {
                let x = if left {
                    f.x1 - sw / 2.0
                } else {
                    f.x0 + sw / 2.0
                };
                let y = ((f.y0 + f.y1) / 2.0).min(f.y0 + 1.05);
                p.line(pt(x, y - 0.06), pt(x, y + 0.06), Pen::Cut);
            }
            // the fields along the bottom are measured, to the middle
            // of the bars between them (a door's fields meet with none)
            if (f.y0 - bottom).abs() < 1e-6 && f.x1 < w - fw - 1e-6 {
                xs.push(f.x1 + if door { 0.0 } else { fw / 2.0 });
            }
        }
        xs.sort_by(|a, b| a.total_cmp(b));
        // the bands one above the other measured on the right, to the
        // middle of the transoms between them (a top light over a door)
        let right = fields.iter().map(|f| f.x1).fold(f64::MIN, f64::max);
        let mut col: Vec<&creabim_core::joinery::Field> = fields
            .iter()
            .filter(|f| (f.x1 - right).abs() < 1e-6)
            .collect();
        col.sort_by(|a, b| a.y0.total_cmp(&b.y0));
        if col.len() > 1 {
            ys = vec![0.0, h];
            for f in &col[..col.len() - 1] {
                ys.push(f.y1 + fw / 2.0);
            }
            ys.sort_by(|a, b| a.total_cmp(b));
        }
    }
    // sizes: the parts under it, the whole under those; heights on its
    // right
    let n = |v: f64| num(model, v);
    let parts = xs.len() > 2;
    if parts {
        for pair in xs.windows(2) {
            p.dim(
                pt(pair[0], 0.0),
                pt(pair[1], 0.0),
                -3.5,
                n(pair[1] - pair[0]),
            );
        }
    }
    p.dim(
        pt(0.0, 0.0),
        pt(w, 0.0),
        if parts { -8.0 } else { -4.0 },
        n(w),
    );
    if spec.is_some() && head > 1e-6 {
        p.dim(pt(w, 0.0), pt(w, h - head), -4.0, n(h - head));
        p.dim(pt(w, h - head), pt(w, h), -4.0, n(head));
        p.dim(pt(w, 0.0), pt(w, h), -9.0, n(h));
    } else if ys.len() > 2 {
        for pair in ys.windows(2) {
            p.dim(pt(w, pair[0]), pt(w, pair[1]), -4.0, n(pair[1] - pair[0]));
        }
        p.dim(pt(w, 0.0), pt(w, h), -9.0, n(h));
    } else {
        // to where its head begins, and the head's rise
        let rise = (o.head.filter(|_| shape.is_some()))
            .map(|x| x.rise_in(w, h))
            .filter(|r| *r > 1e-6 && *r < h - 1e-6);
        if let Some(r) = rise {
            // a stretch too short for its number is left to the other one:
            // beside it the number would run out of the row
            let fits = |v: f64| v * k >= 7.0 || v >= h / 2.0;
            if fits(h - r) {
                p.dim(pt(w, 0.0), pt(w, h - r), -4.0, n(h - r));
            }
            if fits(r) {
                p.dim(pt(w, h - r), pt(w, h), -4.0, n(r));
            }
        }
        let off = if rise.is_some() { -9.0 } else { -4.5 };
        p.dim(pt(w, 0.0), pt(w, h), off, n(h));
    }
}

/// A roof window's drawing, seen from outside, up the slope: its frame,
/// its sash, and how it opens: a centre-pivot sash its axis across the
/// middle (dash and dot) with the halves' triangles, a top-hung one its
/// triangle's point down (hinged at the top), dashed; its sizes.
fn roof_scheme(
    p: &mut Pencil,
    model: &Model,
    w: &creabim_core::roofwindow::RoofWindow,
    at: DVec2,
    k: f64,
) {
    let pt = |x: f64, y: f64| at + DVec2::new(x, y) * k;
    if let Some(d) = w.size().and_then(|z| z.tube).filter(|_| w.is_tunnel()) {
        // a sun tunnel from above: its frame and its round module (the
        // tube's diameter), its frame's sizes
        let (ww, h) = (w.width, w.length);
        p.rect(pt(0.0, 0.0), pt(ww, h), Pen::Cut);
        let r = d / 2000.0;
        let c = (ww / 2.0, h / 2.0);
        for i in 0..32 {
            let a0 = std::f64::consts::TAU * i as f64 / 32.0;
            let a1 = std::f64::consts::TAU * (i + 1) as f64 / 32.0;
            p.line(
                pt(c.0 + r * a0.cos(), c.1 + r * a0.sin()),
                pt(c.0 + r * a1.cos(), c.1 + r * a1.sin()),
                Pen::Symbol,
            );
        }
        let n = |v: f64| num(model, v);
        p.dim(pt(0.0, 0.0), pt(ww, 0.0), -4.0, n(ww));
        p.dim(pt(ww, 0.0), pt(ww, h), -4.5, n(h));
        return;
    }
    if let Some(z) = w.size().filter(|_| w.on_kerb()) {
        // a rooflight from above: its frame, its glazing (a dome's rim
        // dashed round it) and its building opening's size it is named by
        let (ww, h) = w.nominal();
        let (fw, fh) = (w.width, w.length);
        let (x0, y0) = ((ww - fw) / 2.0, (h - fh) / 2.0);
        p.rect(pt(x0, y0), pt(x0 + fw, y0 + fh), Pen::Cut);
        if let Some([gw, gh]) = z.glass {
            let (gw, gh) = (gw / 1000.0, gh / 1000.0);
            let (gx, gy) = ((ww - gw) / 2.0, (h - gh) / 2.0);
            p.rect(pt(gx, gy), pt(gx + gw, gy + gh), Pen::Symbol);
        }
        let n = |v: f64| num(model, v);
        p.dim(pt(0.0, y0), pt(ww, y0), -4.0, n(ww));
        p.dim(pt(x0 + fw, 0.0), pt(x0 + fw, h), -4.5, n(h));
        return;
    }
    let (ww, h) = (w.width, w.length);
    p.rect(pt(0.0, 0.0), pt(ww, h), Pen::Cut);
    let b = w.band();
    p.rect(pt(b, b), pt(ww - b, h - b), Pen::Symbol);
    let (x0, x1, y0, y1) = (b, ww - b, b, h - b);
    let (xm, ym) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    match w.series().map(|s| s.opening) {
        Some(creabim_core::roofwindow::Opening::TopHungPivot) => {
            p.line(pt(x0, y1), pt(xm, y0), Pen::Hidden);
            p.line(pt(x1, y1), pt(xm, y0), Pen::Hidden);
        }
        _ => {
            // the axis, and each half's triangle pointing at it
            p.line(pt(x0 - b * 0.6, ym), pt(x1 + b * 0.6, ym), Pen::Grid);
            p.line(pt(x0, y1), pt(xm, ym), Pen::Hidden);
            p.line(pt(x1, y1), pt(xm, ym), Pen::Hidden);
            p.line(pt(x0, y0), pt(xm, ym), Pen::Hidden);
            p.line(pt(x1, y0), pt(xm, ym), Pen::Hidden);
        }
    }
    let n = |v: f64| num(model, v);
    p.dim(pt(0.0, 0.0), pt(ww, 0.0), -4.0, n(ww));
    p.dim(pt(ww, 0.0), pt(ww, h), -4.5, n(h));
}

/// The scale of a list's drawings: 1:100, smaller where the drawing's
/// column is too narrow for the widest.
fn scale_of(es: &[Entry], cols: &[f64]) -> f64 {
    let widest = es.iter().map(|e| e.opening.width).fold(0.0, f64::max);
    if widest > 0.0 {
        K.min((cols[2] - 20.0).max(5.0) / widest)
    } else {
        K
    }
}

/// How tall the row of `en` is, paper mm: room for its drawing, its
/// words and its levels' names on their side.
fn row_height(en: &Entry, cols: &[f64], exe: usize, k: f64) -> f64 {
    let text_lines = |t: &str, w: f64| wrap(t, w - 3.0, TEXT).len() as f64;
    let need = text_lines(&en.execution, cols[exe])
        .max(text_lines(&en.finish, cols[exe + 1]))
        .max(text_lines(&en.note, cols[exe + 2]))
        * LINE
        + 5.0;
    let names = en
        .counts
        .iter()
        .map(|c| crate::paper::text_width(&tr(&c.0), TEXT) + 4.0)
        .sum::<f64>();
    MIN_ROW
        .max(en.opening.height * k + 17.0)
        .max(need)
        .max(names + TOTAL_ROW)
}

/// The rows a page of a list holds at most, paper mm: as many as an A4
/// standing up takes under the list's title and heading, above the title
/// block (ASR_008: 184 mm of rows).
pub const PAGE: f64 = 184.0;

/// How tall what ends a list is, paper mm: the outer sills (windows), the
/// reveal strips and the note, as [`drawing`] sets them under the rows.
fn tail_height(model: &Model, kind: OpeningKind) -> f64 {
    let row = LINE + 1.0;
    let mut h = 8.0 + 4.0 * 2.0;
    if kind == OpeningKind::Window {
        let n = creabim_core::joinery::outer_sills(model).len();
        if n > 0 {
            h += 12.0 + 7.0 + n as f64 * row;
        }
    }
    let n = creabim_core::joinery::reveal_strips(model, kind == OpeningKind::Door).len();
    if n > 0 {
        h += 12.0 + 7.0 + (n + 1) as f64 * row;
    }
    h
}

/// The kinds of a long list page by page (Okná 1, Okná 2), each page's
/// rows no taller than [`PAGE`] in the columns' own widths; one page
/// for a short list.
pub fn pages(model: &Model, kind: OpeningKind) -> Vec<std::ops::Range<usize>> {
    let es = entries(model, kind);
    let cols: Vec<f64> = columns(kind).iter().map(|c| c.1).collect();
    let exe = if kind == OpeningKind::Door { 6 } else { 5 };
    let k = scale_of(&es, &cols);
    let mut out = vec![];
    let rows: Vec<f64> = es.iter().map(|en| row_height(en, &cols, exe, k)).collect();
    let (mut from, mut h) = (0, 0.0);
    for (i, r) in rows.iter().enumerate() {
        if i > from && h + r > PAGE {
            out.push(from..i);
            from = i;
            h = 0.0;
        }
        h += r;
    }
    // the last page ends with the sills, strips and note: rows it has no
    // room for go on a page of their own before it
    let tail = tail_height(model, kind);
    if h + tail > PAGE && es.len() - from > 1 {
        let mut split = es.len() - 1;
        let mut last = rows[split];
        while split > from + 1 && last + rows[split - 1] + tail <= PAGE {
            split -= 1;
            last += rows[split];
        }
        out.push(from..split);
        from = split;
    }
    out.push(from..es.len());
    out
}

/// The list as a drawing in paper millimetres, its top left corner at
/// the origin; laid out as the lists of PilonDesigner and of Slovak
/// practice: the level's name and the totals turned on their side, the
/// totals boxed, a note on measuring the openings under it all.
pub fn drawing(view: ElementId, title: &str, model: &Model, kind: OpeningKind) -> PlanView {
    let all = entries(model, kind);
    let door = kind == OpeningKind::Door;
    let cols = widths(model, view, kind);
    // one page of a long list; the last ends with the tables and note
    let page = match model.get(view).map(|e| &e.kind) {
        Some(ElementKind::View(v)) => v.page,
        _ => None,
    };
    let split = pages(model, kind);
    let (es, last) = match page {
        Some(n) => {
            let i = (n.max(1) as usize - 1).min(split.len() - 1);
            (&all[split[i].clone()], i + 1 == split.len())
        }
        None => (&all[..], true),
    };
    // the pieces' columns: doors left and right, windows one
    let np = if door { 2 } else { 1 };
    let (lev, pcs, exe) = (3, 4, 4 + np);
    let mut items = vec![];
    let width: f64 = cols.iter().sum();
    let x_of = |i: usize| cols[..i].iter().sum::<f64>();
    let mid_of = |i: usize| x_of(i) + cols[i] / 2.0;
    // one scale for every drawing of the list, small enough for the
    // widest in its column
    let k = scale_of(&all, &cols);
    let mut p = Pencil {
        items: &mut items,
        id: view,
    };
    p.text(
        DVec2::new(0.0, TITLE / 2.0),
        title,
        5.0,
        Anchor::Start,
        false,
    );
    // the heading
    let size_head = if door {
        format!(
            "{}\n{}\n{}",
            tr("Leaf"),
            tr("Structural opening"),
            tr("w × h (mm)")
        )
    } else {
        format!("{}\n{}", tr("Structural opening"), tr("w × h (mm)"))
    };
    let heads: [(usize, String); 6] = [
        (0, tr("Mark")),
        (1, size_head),
        (2, tr("Schematic drawing")),
        (exe, tr("Execution")),
        (exe + 1, tr("Finish")),
        (exe + 2, tr("Note")),
    ];
    for (i, text) in &heads {
        let lines = wrap(text, cols[*i] - 2.0, TEXT);
        let top = -HEAD / 2.0 + (lines.len() as f64 - 1.0) * LINE / 2.0;
        for (n, l) in lines.iter().enumerate() {
            p.text(
                DVec2::new(mid_of(*i), top - n as f64 * LINE),
                l,
                TEXT,
                Anchor::Middle,
                false,
            );
        }
    }
    // the level's name on its side, the pieces' heading small over them
    let small = 1.6;
    p.vtext(
        DVec2::new(mid_of(lev), -HEAD / 2.0),
        &wrap(&tr("Level"), HEAD - 2.0, small).join("\n"),
        small,
        false,
    );
    let pieces: f64 = cols[pcs..exe].iter().sum();
    if door {
        p.text(
            DVec2::new(x_of(pcs) + pieces / 2.0, -2.0),
            &tr("Number of pieces"),
            1.4,
            Anchor::Middle,
            false,
        );
        p.line(
            DVec2::new(x_of(pcs), -4.0),
            DVec2::new(x_of(exe), -4.0),
            Pen::Symbol,
        );
        for i in [pcs, pcs + 1] {
            p.vtext(
                DVec2::new(mid_of(i), -4.0 - (HEAD - 4.0) / 2.0),
                &tr(columns(kind)[i].0),
                small,
                false,
            );
        }
        p.line(
            DVec2::new(x_of(pcs + 1), -4.0),
            DVec2::new(x_of(pcs + 1), -HEAD),
            Pen::Symbol,
        );
    } else {
        let lines = wrap(&tr("Number of pieces"), pieces - 1.0, small);
        let top = -HEAD / 2.0 + (lines.len() as f64 - 1.0) * LINE * 0.4;
        for (n, l) in lines.iter().enumerate() {
            p.text(
                DVec2::new(x_of(pcs) + pieces / 2.0, top - n as f64 * LINE * 0.8),
                l,
                small,
                Anchor::Middle,
                false,
            );
        }
    }
    // the rows
    let mut y = -HEAD;
    let mut ys = vec![0.0, y];
    let shown = |v: u32| {
        if v == 0 {
            "-".to_string()
        } else {
            v.to_string()
        }
    };
    for en in es {
        let o = &en.opening;
        let row = row_height(en, &cols, exe, k);
        p.id = en.ids.first().copied().unwrap_or(view);
        let mid = y - row / 2.0;
        let marks = wrap(&en.mark, cols[0] - 2.0, TEXT);
        for (i, l) in marks.iter().enumerate() {
            p.text(
                DVec2::new(
                    mid_of(0),
                    mid + ((marks.len() as f64 - 1.0) / 2.0 - i as f64) * LINE,
                ),
                l,
                TEXT,
                Anchor::Middle,
                true,
            );
        }
        let size = |w: f64, h: f64| format!("{} × {}", num(model, w), num(model, h));
        match &o.door {
            Some(d) if door => {
                // a pocket needs its whole case left out of the wall
                let rough = match o.sliding() {
                    Some(s) if s.kind == SlideKind::Pocket => s.rough(d.nom_width, d.nom_height),
                    _ => (o.width, o.height),
                };
                p.text(
                    DVec2::new(mid_of(1), mid + LINE),
                    &creabim_core::joinery::leaf_size_text(o, d, &|v| num(model, v)),
                    TEXT,
                    Anchor::Middle,
                    false,
                );
                p.text(
                    DVec2::new(mid_of(1), mid - LINE),
                    &size(rough.0, rough.1),
                    TEXT,
                    Anchor::Middle,
                    false,
                );
            }
            _ => p.text(
                DVec2::new(mid_of(1), mid),
                &size(o.width, o.height),
                TEXT,
                Anchor::Middle,
                false,
            ),
        }
        // the drawing, in the middle of its cell, room for its sizes
        // under it and on its right
        let at = DVec2::new(
            x_of(2) + (cols[2] - o.width * k) / 2.0 - 4.0,
            y - row + (row - o.height * k) / 2.0 + 4.0,
        );
        match &en.roof {
            Some(w) => roof_scheme(&mut p, model, w, at, k),
            None => scheme(&mut p, model, o, at, k),
        }
        // how many on each level, the level's name on its side; the
        // totals boxed under them
        // (a garage door hangs neither left nor right: one number for it)
        let hands = door && !o.is_garage();
        let n = en.counts.len().max(1) as f64;
        let each = (row - TOTAL_ROW) / n;
        for (i, (name, l, r)) in en.counts.iter().enumerate() {
            let cy = y - (i as f64 + 0.5) * each;
            p.vtext(DVec2::new(mid_of(lev), cy), &tr(name), TEXT, false);
            if hands {
                p.text(
                    DVec2::new(mid_of(pcs), cy),
                    &shown(*l),
                    TEXT,
                    Anchor::Middle,
                    false,
                );
                p.text(
                    DVec2::new(mid_of(pcs + 1), cy),
                    &shown(*r),
                    TEXT,
                    Anchor::Middle,
                    false,
                );
            } else {
                p.text(
                    DVec2::new(x_of(pcs) + pieces / 2.0, cy),
                    &shown(*l),
                    TEXT,
                    Anchor::Middle,
                    false,
                );
            }
            if i > 0 {
                let ly = y - i as f64 * each;
                p.line(
                    DVec2::new(x_of(lev), ly),
                    DVec2::new(x_of(exe), ly),
                    Pen::Symbol,
                );
            }
        }
        let bottom = y - row;
        p.rect(
            DVec2::new(x_of(lev), bottom),
            DVec2::new(x_of(exe), bottom + TOTAL_ROW),
            Pen::Cut,
        );
        let (tl, trr) = en.total();
        let ty = bottom + TOTAL_ROW / 2.0;
        p.vtext(DVec2::new(mid_of(lev), ty), &tr("TOTAL"), 1.8, true);
        if hands {
            p.text(
                DVec2::new(mid_of(pcs), ty),
                &shown(tl),
                TEXT,
                Anchor::Middle,
                true,
            );
            p.text(
                DVec2::new(mid_of(pcs + 1), ty),
                &shown(trr),
                TEXT,
                Anchor::Middle,
                true,
            );
            p.line(
                DVec2::new(x_of(pcs + 1), y),
                DVec2::new(x_of(pcs + 1), bottom),
                Pen::Symbol,
            );
        } else {
            p.text(
                DVec2::new(x_of(pcs) + pieces / 2.0, ty),
                &tl.to_string(),
                TEXT,
                Anchor::Middle,
                true,
            );
        }
        p.block(x_of(exe), cols[exe], y, &en.execution);
        p.block(x_of(exe + 1), cols[exe + 1], y, &en.finish);
        p.block(x_of(exe + 2), cols[exe + 2], y, &en.note);
        y = bottom;
        ys.push(y);
    }
    p.id = view;
    if es.is_empty() {
        y -= MIN_ROW / 2.0;
        p.text(
            DVec2::new(width / 2.0, y + MIN_ROW / 4.0),
            &tr(if door {
                "No doors in the model"
            } else {
                "No windows in the model"
            }),
            TEXT,
            Anchor::Middle,
            false,
        );
        ys.push(y);
    }
    for (i, yy) in ys.iter().enumerate() {
        p.line(
            DVec2::new(0.0, *yy),
            DVec2::new(width, *yy),
            if i < 2 || i + 1 == ys.len() {
                Pen::Cut
            } else {
                Pen::Symbol
            },
        );
    }
    for i in 0..=cols.len() {
        // the line between left and right is drawn with the rows
        if door && i == pcs + 1 {
            continue;
        }
        let x = if i == cols.len() { width } else { x_of(i) };
        p.line(
            DVec2::new(x, 0.0),
            DVec2::new(x, y),
            if i == 0 || i == cols.len() {
                Pen::Cut
            } else {
                Pen::Symbol
            },
        );
    }
    crate::annotate::place_dimension_texts(&mut items, 1.0);
    if !last {
        return PlanView { items };
    }
    // under the windows, their outer sills for the list of sheet-metal work
    if !door {
        let sills = creabim_core::joinery::outer_sills(model);
        if !sills.is_empty() {
            let bottom = PlanView {
                items: items.clone(),
            }
            .bounds()
            .map_or(0.0, |b| b.0.y);
            let mut p = Pencil {
                items: &mut items,
                id: view,
            };
            let mut y = bottom - 12.0;
            p.text(
                DVec2::new(0.0, y),
                &tr("Outer window sills (sheet metal)"),
                3.5,
                Anchor::Start,
                false,
            );
            y -= 7.0;
            let cols = [0.0, 20.0, 50.0, 80.0, 110.0];
            let heads = [
                tr("Mark"),
                tr("Length (mm)"),
                tr("Depth (mm)"),
                tr("Girth (mm)"),
                tr("Number of pieces"),
            ];
            for (x, h) in cols.iter().zip(&heads) {
                p.text(DVec2::new(*x, y), h, TEXT, Anchor::Start, false);
            }
            for s in &sills {
                y -= LINE + 1.0;
                // the sheet unfolded, as the table of sheet-metal items has it
                let girth = s.depth + creabim_core::flashing::SILL_EDGES / 1000.0;
                let row = [
                    format!("{}/{}", creabim_core::joinery::SILL_LETTER, s.number),
                    num(model, s.length),
                    num(model, s.depth),
                    num(model, girth),
                    s.windows.len().to_string(),
                ];
                for (x, t) in cols.iter().zip(&row) {
                    p.text(DVec2::new(*x, y), t, TEXT, Anchor::Start, false);
                }
            }
        }
    }
    // the insulation turned into the reveals, billed apart from the
    // walls': thin strips as thick as the reveal is set back
    let strips = creabim_core::joinery::reveal_strips(model, door);
    if !strips.is_empty() {
        let bottom = PlanView {
            items: items.clone(),
        }
        .bounds()
        .map_or(0.0, |b| b.0.y);
        let mut p = Pencil {
            items: &mut items,
            id: view,
        };
        let mut y = bottom - 12.0;
        p.text(
            DVec2::new(0.0, y),
            &tr("Reveal insulation (strips)"),
            3.5,
            Anchor::Start,
            false,
        );
        y -= 7.0;
        // inside the list's width on its A4
        let cols = [0.0, 52.0, 76.0, 100.0, 122.0, 144.0];
        let heads = [
            tr("Material"),
            tr("Thickness (mm)"),
            tr("Width (mm)"),
            tr("Length (m)"),
            tr("Area (m²)"),
            tr("Openings"),
        ];
        for (x, h) in cols.iter().zip(&heads) {
            p.text(DVec2::new(*x, y), h, TEXT, Anchor::Start, false);
        }
        let mut total = 0.0;
        for s in &strips {
            y -= LINE + 1.0;
            total += s.area();
            let material = s
                .material
                .and_then(|m| model.get(m))
                .map_or_else(|| tr("Insulation"), |m| tr(&m.name));
            let row = [
                material,
                num(model, s.thickness),
                num(model, s.width),
                format!("{:.2}", s.length).replace('.', ","),
                format!("{:.2}", s.area()).replace('.', ","),
                s.openings.to_string(),
            ];
            for (x, t) in cols.iter().zip(&row) {
                p.text(DVec2::new(*x, y), t, TEXT, Anchor::Start, false);
            }
        }
        y -= LINE + 1.0;
        p.text(
            DVec2::new(cols[3], y),
            &tr("Total"),
            TEXT,
            Anchor::Start,
            true,
        );
        p.text(
            DVec2::new(cols[4], y),
            &format!("{total:.2}").replace('.', ","),
            TEXT,
            Anchor::Start,
            true,
        );
    }
    // the note every list of Slovak practice ends with
    let bottom = PlanView {
        items: items.clone(),
    }
    .bounds()
    .map_or(0.0, |b| b.0.y);
    let mut p = Pencil {
        items: &mut items,
        id: view,
    };
    let mut y = bottom - 8.0;
    p.text(DVec2::new(0.0, y), &tr("Note:"), 2.5, Anchor::Start, false);
    for line in [
        "Before the openings are made, the structural openings left in the walls must be measured exactly.",
        "The maker and the supplier are chosen by the client.",
    ] {
        p.text(DVec2::new(16.0, y), &tr(line), 2.5, Anchor::Start, false);
        y -= 4.0;
    }
    PlanView { items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::joinery::{apply_door, DoorFrame, DoorSpec, FrameNode};
    use creabim_core::{Document, Transaction};

    fn house() -> Model {
        let mut doc = Document::from_model(creabim_core::sample::sample_house());
        let all: Vec<_> = doc
            .model()
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Opening(_)))
            .cloned()
            .collect();
        let mut tx = Transaction::new("joinery");
        for before in all {
            let mut after = before.clone();
            if let ElementKind::Opening(o) = &mut after.kind {
                match o.kind {
                    OpeningKind::Door => {
                        apply_door(o, DoorSpec::fitting(DoorFrame::Lining, 0.9, 2.02))
                    }
                    OpeningKind::Window => {
                        o.width = 1.2;
                        o.height = 1.5;
                        o.division = Some(FrameNode::parse("v(1:OS-L,1:FIX)").unwrap());
                    }
                    OpeningKind::Hole | OpeningKind::Niche => {}
                }
            }
            tx = tx.replace(before, after);
        }
        doc.commit(tx).unwrap();
        doc.model().clone()
    }

    #[test]
    fn those_alike_are_one_kind_counted_by_level() {
        let m = house();
        let windows = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Window))
            .count() as u32;
        let es = entries(&m, OpeningKind::Window);
        assert_eq!(es.len(), 1, "all the windows were made alike");
        assert_eq!(es[0].total(), (windows, 0));
        assert_eq!(es[0].ids.len() as u32, windows);
        assert!(!es[0].mark.is_empty());
        let ds = entries(&m, OpeningKind::Door);
        assert!(!ds.is_empty());
        let (l, r) = ds.iter().fold((0, 0), |a, e| {
            let t = e.total();
            (a.0 + t.0, a.1 + t.1)
        });
        let doors = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door))
            .count() as u32;
        assert_eq!(l + r, doors);
        // a lining says so in the note
        assert_eq!(ds[0].note, "Timber lining with architraves");
    }

    #[test]
    fn a_shaped_head_is_drawn_and_told() {
        use creabim_core::headshape::{Head, HeadKind};
        let mut doc = Document::from_model(house());
        let id = entries(doc.model(), OpeningKind::Window)[0].ids[0];
        doc.edit(id, "Head shape", |e| {
            if let ElementKind::Opening(o) = &mut e.kind {
                o.head = Some(Head::new(HeadKind::Triangle));
            }
        })
        .unwrap();
        let es = entries(doc.model(), OpeningKind::Window);
        assert_eq!(es.len(), 2, "the shaped one is a kind of its own");
        let en = es.iter().find(|e| e.ids == [id]).unwrap();
        assert!(en.execution.ends_with("(rise of the head 600 mm)"));
        let mut items = vec![];
        let mut p = Pencil {
            items: &mut items,
            id,
        };
        scheme(&mut p, doc.model(), &en.opening, DVec2::ZERO, 10.0);
        // nothing of it lies outside its triangle: 1200 x 1500, 600 of head
        for i in &items {
            if let PlanItem::Line { a, b, .. } = i {
                for q in [a, b] {
                    let top = 15.0 - (q.x - 6.0).abs();
                    assert!(q.y < top + 1e-6, "{q}");
                }
            }
        }
    }

    #[test]
    fn the_list_draws_each_kind_with_its_sizes() {
        let m = house();
        let d = drawing(ElementId::NIL, "Door list", &m, OpeningKind::Door);
        let dims: Vec<&str> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Dimension { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        // 50 | 800 | 50 under 900, and 1970 | 50 beside 2020
        for want in ["800", "900", "1970", "2020", "50"] {
            assert!(dims.contains(&want), "{want} in {dims:?}");
        }
        let texts: Vec<&str> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"800 × 1970") && texts.contains(&"900 × 2020"));
        // the totals and the levels' names stand on their side
        let turned: Vec<&str> = d
            .items
            .iter()
            .filter_map(|i| match i {
                PlanItem::Annotation { item, .. } => Some(item.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(turned.contains(&"TOTAL"), "{turned:?}");
        let (lo, hi) = d.bounds().unwrap();
        assert!(hi.x - lo.x >= columns(OpeningKind::Door).iter().map(|c| c.1).sum::<f64>() - 1e-6);
        let w = drawing(ElementId::NIL, "Window list", &m, OpeningKind::Window);
        // two fields measured under the window, and the whole
        let n = w
            .items
            .iter()
            .filter(|i| matches!(i, PlanItem::Dimension { .. }))
            .count();
        assert_eq!(n, 4);
    }

    #[test]
    fn a_long_list_goes_page_by_page_and_doors_say_where_they_lead() {
        // windows each a size of its own: too many rows for one page
        let h = house();
        let ws: Vec<_> = h
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Window))
            .cloned()
            .collect();
        let mut tx = Transaction::new("sizes");
        for (i, before) in ws.into_iter().enumerate() {
            let mut after = before.clone();
            if let ElementKind::Opening(o) = &mut after.kind {
                o.width = 0.6 + 0.1 * i as f64;
            }
            tx = tx.replace(before, after);
        }
        let mut d = creabim_core::Document::from_model(h);
        d.commit(tx).unwrap();
        let m = d.model().clone();
        let split = pages(&m, OpeningKind::Window);
        assert!(split.len() >= 2, "{split:?}");
        assert_eq!(
            split.last().unwrap().end,
            entries(&m, OpeningKind::Window).len()
        );
        // the sheets: one a page
        let (tx, _) = crate::docset::drawing_set(&m).unwrap();
        let mut d = creabim_core::Document::from_model(m.clone());
        d.commit(tx).unwrap();
        let paged: Vec<u32> = d
            .model()
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::View(v)
                    if matches!(
                        v.kind,
                        creabim_core::ViewKind::Schedule {
                            category: creabim_core::ScheduleCategory::WindowList,
                            ..
                        }
                    ) =>
                {
                    v.page
                }
                _ => None,
            })
            .collect();
        assert_eq!(paged.len(), split.len(), "{paged:?}");
        // a room inside the house: a door in its outer wall leads out
        let level = m.levels().next().unwrap().0.id;
        let walls: Vec<DVec2> = m
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Wall(w) if w.level == level => Some(w.start),
                _ => None,
            })
            .collect();
        let mid = walls.iter().fold(DVec2::ZERO, |a, p| a + *p) / walls.len() as f64;
        let mut tx = Transaction::new("room");
        tx = tx.insert(creabim_core::Element::new(
            "Room",
            ElementKind::Room(creabim_core::Room::new(level, mid)),
        ));
        let mut d = creabim_core::Document::from_model(m);
        d.commit(tx).unwrap();
        let m = d.model();
        let said: Vec<Option<bool>> = m
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door))
            .map(|e| leads_outside(m, e.id))
            .collect();
        assert!(said.iter().any(|x| x.is_some()), "{said:?}");
    }

    #[test]
    fn plastic_windows_in_ral_colours_say_so() {
        let h = house();
        let entry = creabim_core::library::LIBRARY
            .iter()
            .find(|e| e.name == "PVC, RAL 7016 anthracite")
            .unwrap();
        let mat = creabim_core::Element::new(entry.name, ElementKind::Material(entry.material()));
        let mut tx = Transaction::new("pvc").insert(mat.clone());
        for e in h
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(_)))
        {
            let mut after = e.clone();
            if let ElementKind::Opening(o) = &mut after.kind {
                o.material = Some(mat.id);
            }
            tx = tx.replace(e.clone(), after);
        }
        let mut d = creabim_core::Document::from_model(h);
        d.commit(tx).unwrap();
        let w = entries(d.model(), OpeningKind::Window);
        assert!(
            w[0].execution.starts_with("Plastic window profiles"),
            "{}",
            w[0].execution
        );
        assert_eq!(w[0].finish, "PVC, RAL 7016 anthracite");
        let ds = entries(d.model(), OpeningKind::Door);
        assert!(
            ds[0].execution.starts_with("Plastic door"),
            "{}",
            ds[0].execution
        );
    }

    #[test]
    fn a_plastic_door_by_its_frame_and_leaf() {
        let h = house();
        let mut tx = Transaction::new("pvc");
        for e in h
            .iter()
            .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == OpeningKind::Door))
        {
            let mut after = e.clone();
            if let ElementKind::Opening(o) = &mut after.kind {
                let mut d = DoorSpec::fitting(DoorFrame::Plastic, 1.06, 2.05);
                d.leaf = creabim_core::joinery::DoorMaterial::Plastic;
                apply_door(o, d);
            }
            tx = tx.replace(e.clone(), after);
        }
        let mut d = creabim_core::Document::from_model(h);
        d.commit(tx).unwrap();
        let ds = entries(d.model(), OpeningKind::Door);
        assert!(
            ds[0].execution.starts_with("Plastic door"),
            "{}",
            ds[0].execution
        );
        assert_eq!(ds[0].note, "Plastic frame");
        // 900 leaf in a plastic frame: an opening 1060 × 2050
        assert_eq!((ds[0].opening.width, ds[0].opening.height), (1.06, 2.05));
    }

    #[test]
    fn long_text_wraps_at_its_spaces() {
        let lines = wrap(
            "Timber door without glazing, internal, single leaf",
            24.0,
            TEXT,
        );
        assert!(lines.len() >= 2);
        assert!(lines.iter().all(|l| !l.starts_with(' ') && !l.is_empty()));
    }
}
