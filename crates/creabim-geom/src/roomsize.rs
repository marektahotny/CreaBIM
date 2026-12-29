//! The least sizes of a dwelling's rooms by STN 73 4301:2021, chapter 8:
//! floor area, clear height, plan dimensions, the depth behind windows on
//! one side, doorways, the entrance and corridors, the kitchen's room
//! before its units and the WC. What the norm demands and what it only
//! advises are kept apart ([`Check::must`]).
//!
//! The norm's figures are the user's licensed copy, read from a parameter
//! file into the project ([`RULES`]); without them nothing is judged.

use creabim_core::fireparams::{number, ParamTable};
use creabim_core::objects::{self, ObjectCategory};
use creabim_core::room::{self, RoomShape};
use creabim_core::roomtype::RoomType;
use creabim_core::{joinery, levels, polygon, Element, ElementId, ElementKind, Model, OpeningKind};
use glam::{DVec2, DVec3};
use std::collections::{BTreeMap, BinaryHeap};

use crate::scene::SceneItem;

/// The norm's figures by `key`, in the column `value`.
pub const RULES: &str = "room_sizes";
/// The tables the check reads.
pub const TABLES: [&str; 1] = [RULES];

macro_rules! rules {
    (mm: $($mm:ident)*; plain: $($p:ident)*;) => {
        /// The figures read from the table by their names: lengths in
        /// metres (millimetres in the table), areas m², volumes m³,
        /// shares of one.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Rules { $(pub $mm: f64,)* $(pub $p: f64,)* }

        impl Rules {
            pub fn read(tables: &[ParamTable]) -> Option<Rules> {
                let t = tables.iter().find(|t| t.id == RULES)?;
                let v = |k: &str| number(t.cell(k, "value"));
                Some(Rules {
                    $($mm: v(stringify!($mm))? / 1000.0,)*
                    $($p: v(stringify!($p))?,)*
                })
            }
        }
    };
}

rules! {
    mm: height height_attic attic_knee height_hygiene height_kitchen
        sitting_dim bed1_dim bed2_dim depth
        door_width door_height
        entry_width corridor_width entrance_door entrance_door_alter
        counter counter_facing
        wc_width wc_out_opposite wc_out_side wc_in_opposite wc_in_side
        wc_front_out wc_front_in;
    plain: living_area living_area_advised only_living_area
        attic_share attic_height_share bed1_volume bed2_volume
        kitchen kitchen_dining living_kitchen
        a_sitting a_sitting_dining a_bed1 a_bed2 a_child1 a_child2
        a_bathroom a_bathroom_wc a_wc a_wc_basin a_store a_wardrobe;
}

/// What is judged.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Setup {
    /// An alteration of a standing building: narrower doors may stay.
    pub alteration: bool,
    /// How many sleep in a room, where the designer says; the others go
    /// by the beds drawn in them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub beds: BTreeMap<ElementId, u8>,
}

/// What of a room is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Area,
    /// The only living room of its dwelling.
    OnlyRoomArea,
    KitchenArea,
    KitchenDiningArea,
    /// A living room with a kitchen, both together.
    LivingKitchenArea,
    AdvisedArea,
    Height,
    /// The share of an attic room with the full height.
    HeightShare,
    Volume,
    /// The longer plan dimension: at least one has to reach the least.
    Longer,
    Shorter,
    /// The same as [`What::Shorter`], for two beds in a bedroom whose
    /// beds are not known.
    ShorterForTwo,
    Depth,
    DoorWidth,
    DoorHeight,
    EntryWidth,
    CorridorWidth,
    EntranceDoor,
    /// The dwelling's entrance door opens into the entrance.
    EntranceSwing,
    BeforeCounter,
    BetweenCounters,
    WcWidth,
    WcLength,
    WcFront,
}

/// How a measured value is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Length,
    Area,
    Volume,
    Share,
    YesNo,
}

impl What {
    pub fn label(self) -> &'static str {
        match self {
            What::Area => "Floor area",
            What::OnlyRoomArea => "Floor area, the only living room",
            What::KitchenArea => "Floor area of the kitchen",
            What::KitchenDiningArea => "Floor area of the kitchen with dining",
            What::LivingKitchenArea => "Floor area of the living room with the kitchen",
            What::AdvisedArea => "Recommended floor area",
            What::Height => "Clear height",
            What::HeightShare => "Share of the area with the full height",
            What::Volume => "Volume for those sleeping in it",
            What::Longer => "Larger plan dimension",
            What::Shorter => "Smaller plan dimension",
            What::ShorterForTwo => "Smaller plan dimension for two beds",
            What::Depth => "Depth behind the windows on one side",
            What::DoorWidth => "Doorway width",
            What::DoorHeight => "Doorway height over the floor",
            What::EntryWidth => "Free width of the entrance",
            What::CorridorWidth => "Narrowest passage",
            What::EntranceDoor => "Entrance door's width",
            What::EntranceSwing => "Entrance door opens inwards",
            What::BeforeCounter => "Free space before the kitchen units",
            What::BetweenCounters => "Free space between facing kitchen units",
            What::WcWidth => "Width of the WC",
            What::WcLength => "Length of the WC",
            What::WcFront => "Free space before the pan",
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            What::Area
            | What::OnlyRoomArea
            | What::KitchenArea
            | What::KitchenDiningArea
            | What::LivingKitchenArea
            | What::AdvisedArea => Kind::Area,
            What::HeightShare => Kind::Share,
            What::Volume => Kind::Volume,
            What::EntranceSwing => Kind::YesNo,
            _ => Kind::Length,
        }
    }

    /// The value is a most, not a least.
    pub fn is_most(self) -> bool {
        self == What::Depth
    }
}

/// One measure against the norm's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Check {
    pub what: What,
    pub value: f64,
    pub need: f64,
    /// The norm demands it; else it only advises it.
    pub must: bool,
    pub article: &'static str,
}

impl Check {
    pub fn ok(&self) -> bool {
        // to the millimetre and the hundredth of a square metre
        let tol = match self.what.kind() {
            Kind::Length => 6e-4,
            Kind::Share => 1e-3,
            _ => 5e-3,
        };
        if self.what.is_most() {
            self.value <= self.need + tol
        } else {
            self.value >= self.need - tol
        }
    }

    pub fn fault(&self) -> bool {
        self.must && !self.ok()
    }
}

/// One room's sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomSize {
    pub id: ElementId,
    /// The dwelling it belongs to (the room's department).
    pub dwelling: String,
    pub area: f64,
    /// Its plan dimensions, the smaller first.
    pub dims: (f64, f64),
    pub height: f64,
    /// It lies in an attic storey under a sloping ceiling.
    pub sloping: bool,
    /// People sleep in it: how many beds it is judged for, if known.
    pub sleeping: bool,
    pub beds: Option<u8>,
    pub checks: Vec<Check>,
}

impl RoomSize {
    pub fn faults(&self) -> usize {
        self.checks.iter().filter(|c| c.fault()).count()
    }

    pub fn advices(&self) -> usize {
        self.checks.iter().filter(|c| !c.must && !c.ok()).count()
    }
}

/// What a room is to the norm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Sitting,
    /// A bedroom, a children's room, any room people sleep in.
    Sleeping {
        child: bool,
    },
    /// Another living room: dining room, study.
    Living,
    Kitchen,
    /// A living room and a kitchen in one.
    SittingKitchen,
    Hall,
    Toilet,
    Bathroom,
    Store,
    Wardrobe,
}

impl Use {
    fn of(name: &str, r: &creabim_core::Room) -> Option<Use> {
        if room::is_open_air(name, r) {
            return None;
        }
        let text = format!("{} {}", r.occupancy, name).to_lowercase();
        let sits = ["obýv", "obyv", "living", "pobyt"]
            .iter()
            .any(|w| text.contains(w));
        Some(match RoomType::of(&r.occupancy, name) {
            RoomType::Kitchen if sits => Use::SittingKitchen,
            RoomType::Kitchen => Use::Kitchen,
            RoomType::Hall => Use::Hall,
            RoomType::Toilet => Use::Toilet,
            RoomType::Bathroom => Use::Bathroom,
            RoomType::Pantry => Use::Store,
            RoomType::Wardrobe => Use::Wardrobe,
            _ if r.living == Some(false) => return None,
            RoomType::Living if sits => Use::Sitting,
            RoomType::Living | RoomType::Bedroom => Use::Sleeping { child: false },
            RoomType::Children => Use::Sleeping { child: true },
            RoomType::Dining | RoomType::Office => Use::Living,
            _ if r.living == Some(true) => Use::Living,
            _ => return None,
        })
    }

    fn is_living(self) -> bool {
        matches!(
            self,
            Use::Sitting | Use::Sleeping { .. } | Use::Living | Use::SittingKitchen
        )
    }
}

/// A room with its shape, as the checks need it.
struct Space<'a> {
    e: &'a Element,
    r: &'a creabim_core::Room,
    usage: Option<Use>,
    shape: RoomShape,
}

impl Space<'_> {
    fn dwelling(&self) -> &str {
        self.r.department.trim()
    }

    /// The room separators it is open across.
    fn open_sides(&self, model: &Model) -> Vec<ElementId> {
        let mut out: Vec<ElementId> = vec![];
        for id in self.shape.bounded_by.iter().flatten() {
            let sep = model
                .get(*id)
                .is_some_and(|e| matches!(e.kind, ElementKind::RoomSeparator(_)));
            if sep && !out.contains(id) {
                out.push(*id);
            }
        }
        out
    }
}

/// A doorway of a room.
struct Doorway {
    /// The middle of the opening in the wall's face towards the room.
    at: DVec2,
    /// Square to the wall, into the room.
    inward: DVec2,
    width: f64,
    /// Its head over the floor.
    height: f64,
    /// Its leaf turns into the room, out of it, or it has none that turns.
    into: Option<bool>,
    door: bool,
    /// A point beyond it.
    beyond: DVec2,
}

fn doorways(model: &Model, s: &Space) -> Vec<Doorway> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let door = o.kind == OpeningKind::Door;
        let hole = o.kind == OpeningKind::Hole && !o.is_penetration();
        if !door && !hole {
            continue;
        }
        let Some(ElementKind::Wall(w)) = model.get(o.host).map(|h| &h.kind) else {
            continue;
        };
        let sill = o.sill_from_floor(model);
        if w.level != s.r.level || (hole && sill > 0.05) || o.width < 0.4 {
            continue;
        }
        let u = (o.offset + o.width / 2.0).min(w.length());
        let Some(along) = w.tangent_at(u).try_normalize() else {
            continue;
        };
        let left = along.perp();
        let face = |n: DVec2| w.place(u, 0.0) + n * (w.thickness / 2.0);
        let inside = |n: DVec2| polygon::contains(&s.shape.outline, face(n) + n * 0.1);
        let inward = if inside(left) {
            left
        } else if inside(-left) {
            -left
        } else {
            continue;
        };
        let (width, height) = joinery::clear_passage(o).unwrap_or((o.width, o.height));
        let slides = o.is_garage() || o.sliding().is_some() || {
            let (fields, _) =
                joinery::division_of(o).layout_of(true, o.width, o.height, joinery::frame_width(o));
            fields.iter().any(|f| f.sash.op.slides_left().is_some())
        };
        let opens = if o.faces_left(w) { left } else { -left };
        out.push(Doorway {
            at: face(inward),
            inward,
            width,
            height: height + sill,
            into: (door && !slides).then(|| opens.dot(inward) > 0.0),
            door,
            beyond: face(-inward) - inward * 0.1,
        });
    }
    out
}

/// A thing standing on the floor: its outline, its front's middle and the
/// way it faces.
struct Thing {
    outline: Vec<DVec2>,
    front: [DVec2; 3],
    middle: DVec2,
    facing: DVec2,
    category: ObjectCategory,
    ifc: String,
    width: f64,
    dining: bool,
}

fn things(model: &Model, level: ElementId) -> Vec<Thing> {
    let floor = model.level(level).map_or(0.0, |l| l.elevation);
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Object(o) = &e.kind else {
            continue;
        };
        if o.level != level || !o.route.is_empty() {
            continue;
        }
        let Some(t) = objects::type_of(model, e) else {
            continue;
        };
        let (lo, hi) = t.bounds();
        let base = objects::base_z_of(model, o, t) - floor;
        // what stands in one's way: neither hung over the head nor lying
        // on the floor
        if base + lo.z > 1.0 || base + hi.z < 0.2 || t.category == ObjectCategory::Entourage {
            continue;
        }
        let p = |x: f64, y: f64| o.to_plan(DVec2::new(x, y));
        let at = |k: f64| p(lo.x + (hi.x - lo.x) * k, lo.y);
        let name = e.name.to_lowercase();
        out.push(Thing {
            outline: vec![p(lo.x, lo.y), p(hi.x, lo.y), p(hi.x, hi.y), p(lo.x, hi.y)],
            front: [at(0.15), at(0.5), at(0.85)],
            middle: p((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0),
            facing: o.facing(),
            category: t.category,
            ifc: t.ifc.predefined.to_uppercase(),
            width: hi.x - lo.x,
            dining: t.category == ObjectCategory::Dining
                && (t.ifc.predefined.eq_ignore_ascii_case("TABLE")
                    || name.contains("table")
                    || name.contains("stôl")),
        });
    }
    out
}

fn nearest_on(p: DVec2, a: DVec2, b: DVec2) -> DVec2 {
    let ab = b - a;
    let k = (p - a).dot(ab) / ab.length_squared().max(1e-18);
    a + ab * k.clamp(0.0, 1.0)
}

/// The free floor: a room's outline less what stands in it.
struct Floor<'a> {
    outline: &'a [DVec2],
    taken: Vec<&'a [DVec2]>,
}

impl Floor<'_> {
    fn edges(&self) -> impl Iterator<Item = (DVec2, DVec2)> + '_ {
        std::iter::once(self.outline)
            .chain(self.taken.iter().copied())
            .flat_map(|o| (0..o.len()).map(move |i| (o[i], o[(i + 1) % o.len()])))
    }

    fn free(&self, p: DVec2) -> bool {
        polygon::contains(self.outline, p) && !self.taken.iter().any(|o| polygon::contains(o, p))
    }

    /// How far the nearest edge is and where, for a point in the free.
    fn reach(&self, p: DVec2) -> (f64, DVec2) {
        self.edges()
            .map(|(a, b)| {
                let q = nearest_on(p, a, b);
                (q.distance(p), q)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, p))
    }

    /// How far one gets from `p` along `d` (a unit).
    fn ray(&self, p: DVec2, d: DVec2) -> f64 {
        self.edges()
            .filter_map(|(a, b)| ray_hits(p, d, a, b))
            .fold(f64::INFINITY, f64::min)
    }

    /// The largest circle the free floor holds: its middle and radius, to
    /// half a millimetre (cells halved from the best on).
    fn circle(&self) -> (DVec2, f64) {
        struct Cell(f64, DVec2, f64);
        impl PartialEq for Cell {
            fn eq(&self, o: &Self) -> bool {
                self.0 == o.0
            }
        }
        impl Eq for Cell {}
        impl PartialOrd for Cell {
            fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
                Some(self.cmp(o))
            }
        }
        impl Ord for Cell {
            fn cmp(&self, o: &Self) -> std::cmp::Ordering {
                self.0.total_cmp(&o.0)
            }
        }
        let signed = |p: DVec2| {
            let d = self.reach(p).0;
            if self.free(p) {
                d
            } else {
                -d
            }
        };
        let (lo, hi) = bounds(self.outline);
        let h = ((hi - lo).min_element() / 2.0).max(0.05);
        let mut best = (self.outline[0], 0.0);
        let mut heap = BinaryHeap::new();
        let put = |heap: &mut BinaryHeap<Cell>, best: &mut (DVec2, f64), c: DVec2, h: f64| {
            let d = signed(c);
            if d > best.1 {
                *best = (c, d);
            }
            // no point of the cell is further from the edges than this
            let most = d + h * std::f64::consts::SQRT_2;
            if most > best.1 + 2.5e-4 {
                heap.push(Cell(most, c, h));
            }
        };
        let mut x = lo.x + h;
        while x - h < hi.x {
            let mut y = lo.y + h;
            while y - h < hi.y {
                put(&mut heap, &mut best, DVec2::new(x, y), h);
                y += 2.0 * h;
            }
            x += 2.0 * h;
        }
        let mut turns = 0;
        while let Some(Cell(most, c, h)) = heap.pop() {
            turns += 1;
            if most <= best.1 + 2.5e-4 || turns > 20_000 {
                break;
            }
            for (i, j) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let c = c + DVec2::new(i, j) * (h / 2.0);
                put(&mut heap, &mut best, c, h / 2.0);
            }
        }
        best
    }

    /// The narrowest place of the widest way joining all of `ends`
    /// (points on the edge with the way in): how wide it is.
    fn passage(&self, ends: &[(DVec2, DVec2)]) -> Option<f64> {
        const CELL: f64 = 0.02;
        let (lo, hi) = bounds(self.outline);
        let size = ((hi - lo) / CELL).ceil();
        let (nx, ny) = (size.x as usize + 1, size.y as usize + 1);
        // a hall is not that large
        if nx * ny > 2_000_000 {
            return None;
        }
        let at = |k: usize| lo + DVec2::new((k % nx) as f64, (k / nx) as f64) * CELL;
        let wide: Vec<f64> = (0..nx * ny)
            .map(|k| {
                let p = at(k);
                if self.free(p) {
                    self.reach(p).0
                } else {
                    0.0
                }
            })
            .collect();
        // each end begins at the roomiest place before its doorway or just
        // beside it (a doorway by the corridor's end)
        let starts: Vec<usize> = ends
            .iter()
            .filter_map(|(p, d)| {
                let steps = |from: DVec2, way: DVec2, most: f64| {
                    let far = self.ray(from + way * 1e-3, way).min(most);
                    (0..=(far / CELL) as usize).map(move |i| from + way * (i as f64 * CELL))
                };
                steps(*p, *d, 1.2)
                    .flat_map(|q| {
                        let side = d.perp();
                        steps(q, side, 0.6).chain(steps(q, -side, 0.6))
                    })
                    .map(|q| {
                        let q = ((q - lo) / CELL).round();
                        q.x.max(0.0) as usize + (q.y.max(0.0) as usize) * nx
                    })
                    .filter(|k| wide.get(*k).is_some_and(|w| *w > 0.0))
                    .max_by(|a, b| wide[*a].total_cmp(&wide[*b]))
            })
            .collect();
        if starts.len() < 2 {
            return None;
        }
        // the floor flooded from its roomiest places until the starts meet
        let mut order: Vec<usize> = (0..wide.len()).filter(|k| wide[*k] > 0.0).collect();
        order.sort_by(|a, b| wide[*b].total_cmp(&wide[*a]));
        let mut up: Vec<usize> = (0..wide.len()).collect();
        fn root(up: &mut [usize], mut k: usize) -> usize {
            while up[k] != k {
                up[k] = up[up[k]];
                k = up[k];
            }
            k
        }
        let mut wet = vec![false; wide.len()];
        for k in order {
            wet[k] = true;
            let (x, y) = (k % nx, k / nx);
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (i, j) = (x as i64 + dx, y as i64 + dy);
                    if i < 0 || j < 0 || i >= nx as i64 || j >= ny as i64 {
                        continue;
                    }
                    let m = i as usize + j as usize * nx;
                    if wet[m] {
                        let (a, b) = (root(&mut up, k), root(&mut up, m));
                        up[a] = b;
                    }
                }
            }
            let one = root(&mut up, starts[0]);
            if starts.iter().all(|s| wet[*s] && root(&mut up, *s) == one) {
                // measured across, from the nearest edge to the one facing,
                // there and round it (the place may lie by a mere corner)
                let clear = 2.0 * wide[k];
                let mut across = clear + 2.0 * CELL * std::f64::consts::SQRT_2;
                for dy in -15i64..=15 {
                    for dx in -15i64..=15 {
                        let (i, j) = (x as i64 + dx, y as i64 + dy);
                        if i < 0 || j < 0 || i >= nx as i64 || j >= ny as i64 {
                            continue;
                        }
                        let m = i as usize + j as usize * nx;
                        if wide[m] < wide[k] - CELL / 2.0 {
                            continue;
                        }
                        let c = at(m);
                        let (d, q) = self.reach(c);
                        across = across.min(d + self.ray(c, (c - q).normalize_or_zero()));
                    }
                }
                return Some(across.max(clear));
            }
        }
        // something stands across the way
        Some(0.0)
    }
}

fn ray_hits(p: DVec2, d: DVec2, a: DVec2, b: DVec2) -> Option<f64> {
    let e = b - a;
    let den = d.perp_dot(e);
    if den.abs() < 1e-9 * e.length() {
        return None;
    }
    let t = (a - p).perp_dot(e) / den;
    let u = (a - p).perp_dot(d) / den;
    (t > 1e-6 && (-1e-6..=1.0 + 1e-6).contains(&u)).then_some(t)
}

fn bounds(o: &[DVec2]) -> (DVec2, DVec2) {
    o.iter()
        .fold((DVec2::MAX, DVec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)))
}

/// The way a room's longest edge runs.
fn main_axis(o: &[DVec2]) -> DVec2 {
    let n = o.len();
    (0..n)
        .map(|i| o[(i + 1) % n] - o[i])
        .max_by(|a, b| a.length().total_cmp(&b.length()))
        .and_then(|d| d.try_normalize())
        .unwrap_or(DVec2::X)
}

/// A room's plan dimensions: the largest circle it holds across, and the
/// longer of the straight ways through that circle's middle along the
/// room's sides.
fn dimensions(o: &[DVec2]) -> (f64, f64) {
    let f = Floor {
        outline: o,
        taken: vec![],
    };
    let (c, r) = f.circle();
    let x = main_axis(o);
    let way = |d: DVec2| f.ray(c, d) + f.ray(c, -d);
    let long = way(x).max(way(x.perp()));
    (2.0 * r, long.max(2.0 * r))
}

/// The undersides over the rooms: of the floors, roofs and ceilings.
struct Over(Vec<([DVec3; 3], bool)>);

/// The clear heights over a room's floor.
struct Heights {
    /// Each cell's height, and whether a slope gives it.
    cells: Vec<(f64, bool)>,
    cell: f64,
}

impl Over {
    fn of(model: &Model, scene: &[SceneItem]) -> Self {
        let mut out = vec![];
        for it in scene {
            let over = model.get(it.id).is_some_and(|e| {
                matches!(
                    e.kind,
                    ElementKind::Slab(_) | ElementKind::Roof(_) | ElementKind::Ceiling(_)
                )
            });
            if !over || it.ghost {
                continue;
            }
            for t in it.mesh.indices.chunks_exact(3) {
                let nz = it.mesh.normals[t[0] as usize][2];
                if nz > -0.05 {
                    continue;
                }
                let p = [t[0], t[1], t[2]]
                    .map(|i| glam::Vec3::from(it.mesh.positions[i as usize]).as_dvec3());
                out.push((p, nz > -0.9995));
            }
        }
        Self(out)
    }

    fn heights(&self, outline: &[DVec2], floor: f64, most: Option<f64>, else_: f64) -> Heights {
        const CELL: f64 = 0.05;
        let (lo, hi) = bounds(outline);
        let size = ((hi - lo) / CELL).ceil().max(DVec2::ONE);
        let (nx, ny) = (size.x as usize, size.y as usize);
        let mut low = vec![(f64::INFINITY, false); nx * ny];
        for ([a, b, c], sloped) in &self.0 {
            // the floor's own slab lies under it
            let least = if *sloped { floor } else { floor + 0.5 };
            let d = (b - a).truncate().perp_dot((c - a).truncate());
            if d.abs() < 1e-12 || a.z.max(b.z).max(c.z) <= least {
                continue;
            }
            let (tlo, thi) = bounds(&[a.truncate(), b.truncate(), c.truncate()]);
            if thi.x < lo.x || thi.y < lo.y || tlo.x > hi.x || tlo.y > hi.y {
                continue;
            }
            let from = ((tlo - lo) / CELL).floor().max(DVec2::ZERO);
            let to = ((thi - lo) / CELL).ceil().min(size);
            for j in from.y as usize..to.y as usize {
                for i in from.x as usize..to.x as usize {
                    let q = lo + DVec2::new(i as f64 + 0.5, j as f64 + 0.5) * CELL;
                    let l2 = (b - a).truncate().perp_dot(q - a.truncate()) / d;
                    let l1 = (q - a.truncate()).perp_dot((c - a).truncate()) / d;
                    let l0 = 1.0 - l1 - l2;
                    if l0 < -1e-9 || l1 < -1e-9 || l2 < -1e-9 {
                        continue;
                    }
                    let z = a.z * l0 + b.z * l1 + c.z * l2;
                    let k = j * nx + i;
                    if z > least && z - floor < low[k].0 {
                        low[k] = (z - floor, *sloped);
                    }
                }
            }
        }
        let mut cells = vec![];
        for j in 0..ny {
            for i in 0..nx {
                let q = lo + DVec2::new(i as f64 + 0.5, j as f64 + 0.5) * CELL;
                if !polygon::contains(outline, q) {
                    continue;
                }
                let (mut z, mut s) = low[j * nx + i];
                if !z.is_finite() {
                    (z, s) = (else_, false);
                }
                if let Some(m) = most.filter(|m| *m < z) {
                    (z, s) = (m, false);
                }
                cells.push((z, s));
            }
        }
        Heights { cells, cell: CELL }
    }
}

impl Heights {
    /// The least height, but for a hundredth of the area.
    fn least(&self) -> f64 {
        let mut z: Vec<f64> = self.cells.iter().map(|c| c.0).collect();
        z.sort_by(f64::total_cmp);
        z.get(z.len() / 100).copied().unwrap_or(0.0)
    }

    fn count(&self, f: impl Fn(&(f64, bool)) -> bool) -> f64 {
        self.cells.iter().filter(|c| f(c)).count() as f64
    }

    fn sloped(&self) -> f64 {
        self.count(|c| c.1)
    }

    /// Of the area that counts (over 1,3 m), the share at least `h` high.
    fn share(&self, h: f64) -> f64 {
        let all = self.count(|c| c.0 >= crate::roomlegend::LEAST_COUNTED_HEIGHT);
        self.count(|c| c.0 >= h - 1e-3) / all.max(1.0)
    }

    fn volume(&self) -> f64 {
        self.cells.iter().map(|c| c.0).sum::<f64>() * self.cell * self.cell
    }
}

/// The sizes of every room of a dwelling in the model.
pub fn check(model: &Model, scene: &[SceneItem], rules: &Rules, setup: &Setup) -> Vec<RoomSize> {
    let mut out = vec![];
    let over = Over::of(model, scene);
    let roofs = crate::roomlegend::Undersides::of(model);
    let mut spaces: Vec<Space> = vec![];
    for e in model.iter() {
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if let Some(shape) = room::shape_of(model, r) {
            spaces.push(Space {
                e,
                r,
                usage: Use::of(&e.name, r),
                shape,
            });
        }
    }
    spaces.sort_by(|a, b| a.r.number.cmp(&b.r.number));
    // without plaster, as the room legend states them
    let areas: Vec<f64> = spaces
        .iter()
        .map(|s| crate::roomlegend::counted_area(model, &roofs, s.r))
        .collect();
    for (level, _, _) in levels::sorted(model) {
        let here: Vec<usize> = (0..spaces.len())
            .filter(|i| spaces[*i].r.level == level)
            .collect();
        if here.is_empty() {
            continue;
        }
        let floor = model.level(level).map_or(0.0, |l| l.elevation);
        let heights: Vec<Heights> = here
            .iter()
            .map(|i| {
                let s = &spaces[*i];
                over.heights(
                    &s.shape.outline,
                    floor,
                    s.r.height,
                    room::height(model, s.r),
                )
            })
            .collect();
        // an attic: a third of its floor under a slope that comes down low
        // (8.3.5)
        let all: f64 = heights.iter().map(|h| h.cells.len() as f64).sum();
        let sloped: f64 = heights.iter().map(Heights::sloped).sum();
        let knee = heights
            .iter()
            .flat_map(|h| h.cells.iter().filter(|c| c.1).map(|c| c.0))
            .fold(f64::INFINITY, f64::min);
        let attic = sloped >= all * rules.attic_share - 1e-9 && knee <= rules.attic_knee + 0.1;
        let things = things(model, level);
        for (h, i) in heights.iter().zip(&here) {
            let s = &spaces[*i];
            let Some(usage) = s.usage else {
                continue;
            };
            let with = Room {
                model,
                rules,
                setup,
                spaces: &spaces,
                areas: &areas,
                things: &things,
                heights: h,
                attic,
                i: *i,
            };
            out.push(with.sizes(usage));
        }
    }
    out
}

/// One room among the others.
struct Room<'a> {
    model: &'a Model,
    rules: &'a Rules,
    setup: &'a Setup,
    spaces: &'a [Space<'a>],
    areas: &'a [f64],
    things: &'a [Thing],
    heights: &'a Heights,
    attic: bool,
    i: usize,
}

impl Room<'_> {
    fn space(&self) -> &Space<'_> {
        &self.spaces[self.i]
    }

    fn mine(&self) -> impl Iterator<Item = &Thing> {
        let o = &self.space().shape.outline;
        self.things
            .iter()
            .filter(move |t| polygon::contains(o, t.middle))
    }

    /// The rooms it is open to across a room separator.
    fn joined(&self) -> impl Iterator<Item = usize> + '_ {
        let mine = self.space().open_sides(self.model);
        (0..self.spaces.len()).filter(move |j| {
            *j != self.i
                && self.spaces[*j].r.level == self.space().r.level
                && self.spaces[*j]
                    .open_sides(self.model)
                    .iter()
                    .any(|s| mine.contains(s))
        })
    }

    fn sizes(&self, usage: Use) -> RoomSize {
        let s = self.space();
        let area = self.areas[self.i];
        let dims = dimensions(&s.shape.outline);
        let sleeping = matches!(usage, Use::Sleeping { .. });
        let beds = if sleeping { self.beds() } else { None };
        let sloping = self.attic && self.heights.sloped() > 0.02 * self.heights.cells.len() as f64;
        let mut out = RoomSize {
            id: s.e.id,
            dwelling: s.dwelling().to_string(),
            area,
            dims,
            height: self.heights.least(),
            sloping,
            sleeping,
            beds,
            checks: vec![],
        };
        let doors = doorways(self.model, s);
        let c = &mut out.checks;
        self.areas_of(usage, area, beds, c);
        self.heights_of(usage, sloping, beds, c);
        if usage.is_living() {
            self.dims_of(usage, dims, beds, c);
            self.doors_of(&doors, c);
        }
        match usage {
            Use::Hall => self.hall(&doors, c),
            Use::Toilet => self.toilet(&doors, dims, c),
            Use::Kitchen | Use::SittingKitchen => self.counters(c),
            _ => {}
        }
        out
    }

    /// How many sleep in it: as told, else by its beds.
    fn beds(&self) -> Option<u8> {
        if let Some(n) = self.setup.beds.get(&self.space().e.id) {
            return Some((*n).clamp(1, 2));
        }
        let n: u8 = self
            .mine()
            .filter(|t| t.ifc == "BED")
            .map(|t| if t.width > 1.35 { 2 } else { 1 })
            .fold(0, u8::saturating_add);
        (n > 0).then_some(n.min(2))
    }

    fn areas_of(&self, usage: Use, area: f64, beds: Option<u8>, out: &mut Vec<Check>) {
        let r = self.rules;
        let mut put = |what, value, need, must, article| {
            out.push(Check {
                what,
                value,
                need,
                must,
                article,
            })
        };
        let dining = self.mine().any(|t| t.dining);
        let two = beds == Some(2);
        match usage {
            Use::SittingKitchen => {
                put(
                    What::LivingKitchenArea,
                    area,
                    r.living_kitchen,
                    true,
                    "8.4.6",
                );
            }
            Use::Kitchen => {
                let sitting = self
                    .joined()
                    .find(|j| self.spaces[*j].usage == Some(Use::Sitting));
                if let Some(j) = sitting {
                    let both = area + self.areas[j];
                    put(
                        What::LivingKitchenArea,
                        both,
                        r.living_kitchen,
                        true,
                        "8.4.6",
                    );
                } else if dining {
                    put(
                        What::KitchenDiningArea,
                        area,
                        r.kitchen_dining,
                        true,
                        "8.4.6",
                    );
                } else {
                    put(What::KitchenArea, area, r.kitchen, true, "8.4.6");
                }
            }
            u if u.is_living() => {
                // the only one of its dwelling
                let mine = self.space().dwelling();
                let only = self
                    .spaces
                    .iter()
                    .filter(|s| s.dwelling() == mine && s.usage.is_some_and(Use::is_living))
                    .count()
                    == 1;
                if only {
                    put(What::OnlyRoomArea, area, r.only_living_area, true, "8.3.1");
                } else {
                    put(What::Area, area, r.living_area, true, "8.3.1");
                }
            }
            _ => {}
        }
        let basin = self.mine().any(|t| t.ifc == "WASHHANDBASIN");
        let pan = self.mine().any(|t| t.ifc == "TOILETPAN");
        let advised = match usage {
            Use::Sitting if dining => r.a_sitting_dining,
            Use::Sitting => r.a_sitting,
            Use::Sleeping { child: true } if two => r.a_child2,
            Use::Sleeping { child: true } => r.a_child1,
            Use::Sleeping { .. } if two => r.a_bed2,
            Use::Sleeping { .. } => r.a_bed1,
            Use::Living => r.living_area_advised,
            Use::Bathroom if pan => r.a_bathroom_wc,
            Use::Bathroom => r.a_bathroom,
            Use::Toilet if basin => r.a_wc_basin,
            Use::Toilet => r.a_wc,
            Use::Store => r.a_store,
            Use::Wardrobe => r.a_wardrobe,
            _ => return,
        };
        let article = if usage == Use::Living { "8.3.1" } else { "A.1" };
        put(What::AdvisedArea, area, advised, false, article);
    }

    fn heights_of(&self, usage: Use, sloping: bool, beds: Option<u8>, out: &mut Vec<Check>) {
        let r = self.rules;
        let h = self.heights;
        let living = if self.attic { r.height_attic } else { r.height };
        let mut put = |what, value, need, must, article| {
            out.push(Check {
                what,
                value,
                need,
                must,
                article,
            })
        };
        match usage {
            u if u.is_living() && sloping => {
                put(
                    What::HeightShare,
                    h.share(living),
                    r.attic_height_share,
                    true,
                    "8.3.4",
                );
                if let (true, Some(n)) = (matches!(u, Use::Sleeping { .. }), beds) {
                    let need = if n > 1 { r.bed2_volume } else { r.bed1_volume };
                    put(What::Volume, h.volume(), need, true, "8.3.4");
                }
            }
            u if u.is_living() => put(What::Height, h.least(), living, true, "8.3.2"),
            Use::Kitchen if sloping => {
                put(
                    What::HeightShare,
                    h.share(living),
                    r.attic_height_share,
                    false,
                    "8.4.9",
                );
            }
            Use::Kitchen => put(What::Height, h.least(), r.height_kitchen, true, "8.4.9"),
            // under a slope the full height is wanted where one stands
            Use::Bathroom | Use::Toilet if sloping => {
                let share = h.share(r.height_hygiene);
                put(
                    What::HeightShare,
                    share,
                    r.attic_height_share,
                    false,
                    "8.5.8",
                );
            }
            Use::Bathroom | Use::Toilet => {
                put(What::Height, h.least(), r.height_hygiene, true, "8.5.8");
            }
            _ => {}
        }
    }

    fn dims_of(&self, usage: Use, dims: (f64, f64), beds: Option<u8>, out: &mut Vec<Check>) {
        let r = self.rules;
        let mut put = |what, value, need, must, article| {
            out.push(Check {
                what,
                value,
                need,
                must,
                article,
            })
        };
        let need = match usage {
            Use::Sitting | Use::SittingKitchen => Some(r.sitting_dim),
            Use::Sleeping { .. } if beds == Some(2) => Some(r.bed2_dim),
            Use::Sleeping { .. } => Some(r.bed1_dim),
            _ => None,
        };
        if let Some(need) = need {
            // the norm asks it of one dimension at least; the smaller one
            // is worth knowing too
            put(What::Longer, dims.1, need, true, "8.3.9");
            put(What::Shorter, dims.0, need, false, "8.3.9");
            if matches!(usage, Use::Sleeping { .. }) && beds.is_none() {
                put(What::ShorterForTwo, dims.0, r.bed2_dim, false, "8.3.9");
            }
        }
        // the depth is limited in rooms of the least height
        let living = if self.attic { r.height_attic } else { r.height };
        if self.heights.least() <= living + 0.05 {
            if let Some(d) = self.depth() {
                put(What::Depth, d, r.depth, false, "8.3.9");
            }
        }
    }

    /// How deep the room is behind its windows, if they all look one way.
    fn depth(&self) -> Option<f64> {
        let s = self.space();
        let mut ways = vec![];
        for l in crate::sunlight::lights(self.model) {
            if l.level != s.r.level || !polygon::contains(&s.shape.outline, l.inside) {
                continue;
            }
            // one from above lights the depth too
            ways.push((l.inside, l.way_out()?));
        }
        let first = ways.first()?.1;
        if ways.iter().any(|w| w.1.dot(first) < 0.7) {
            return None;
        }
        let f = Floor {
            outline: &s.shape.outline,
            taken: vec![],
        };
        ways.iter()
            .map(|(p, out)| f.ray(*p, -*out) + f.ray(*p, *out))
            .filter(|d| d.is_finite())
            .max_by(f64::total_cmp)
    }

    /// The doorway into a living room: the best it has.
    fn doors_of(&self, doors: &[Doorway], out: &mut Vec<Check>) {
        let r = self.rules;
        if self.joined().next().is_some() {
            return;
        }
        let fits = |d: &Doorway| {
            (d.width / r.door_width)
                .min(d.height / r.door_height)
                .min(1.0)
        };
        let best = doors
            .iter()
            .filter(|d| !self.is_outside(d.beyond))
            .max_by(|a, b| fits(a).total_cmp(&fits(b)));
        let Some(d) = best else {
            return;
        };
        let must = !self.setup.alteration;
        out.push(Check {
            what: What::DoorWidth,
            value: d.width,
            need: r.door_width,
            must,
            article: "8.3.10",
        });
        out.push(Check {
            what: What::DoorHeight,
            value: d.height,
            need: r.door_height,
            must: true,
            article: "8.3.10",
        });
    }

    /// The room at a point of this storey.
    fn room_at(&self, p: DVec2) -> Option<&Space<'_>> {
        let level = self.space().r.level;
        self.spaces
            .iter()
            .find(|s| s.r.level == level && polygon::contains(&s.shape.outline, p))
    }

    /// Outdoors: in no room, or on a terrace.
    fn is_outside(&self, p: DVec2) -> bool {
        self.room_at(p)
            .is_none_or(|s| room::is_open_air(&s.e.name, s.r))
    }

    fn hall(&self, doors: &[Doorway], out: &mut Vec<Check>) {
        let r = self.rules;
        let s = self.space();
        let mut put = |what, value, need, must, article| {
            out.push(Check {
                what,
                value,
                need,
                must,
                article,
            })
        };
        let taken: Vec<&[DVec2]> = self
            .mine()
            .filter(|t| !t.category.is_services())
            .map(|t| t.outline.as_slice())
            .collect();
        let f = Floor {
            outline: &s.shape.outline,
            taken,
        };
        // the dwelling's own way in: from outdoors, or from the common
        // corridor of a house with more dwellings
        let entrance = doors.iter().find(|d| {
            d.door
                && (self.is_outside(d.beyond)
                    || (!s.dwelling().is_empty()
                        && self
                            .room_at(d.beyond)
                            .is_some_and(|o| o.dwelling() != s.dwelling())))
        });
        if let Some(d) = entrance {
            put(
                What::EntryWidth,
                2.0 * f.circle().1,
                r.entry_width,
                true,
                "8.4.2",
            );
            let need = if self.setup.alteration {
                r.entrance_door_alter
            } else {
                r.entrance_door
            };
            put(What::EntranceDoor, d.width, need, true, "8.4.2");
            if let Some(into) = d.into {
                put(
                    What::EntranceSwing,
                    f64::from(u8::from(into)),
                    1.0,
                    true,
                    "8.4.2",
                );
            }
        }
        // where the way from door to door is narrowest
        let ends: Vec<(DVec2, DVec2)> = doors.iter().map(|d| (d.at, d.inward)).collect();
        if let Some(w) = f.passage(&ends) {
            put(What::CorridorWidth, w, r.corridor_width, true, "8.4.2");
        }
    }

    fn toilet(&self, doors: &[Doorway], dims: (f64, f64), out: &mut Vec<Check>) {
        let r = self.rules;
        let s = self.space();
        let f = Floor {
            outline: &s.shape.outline,
            taken: vec![],
        };
        let pan = self.mine().find(|t| t.ifc == "TOILETPAN");
        let (width, length, way) = match pan {
            Some(t) => {
                let side = t.facing.perp();
                (
                    f.ray(t.middle, side) + f.ray(t.middle, -side),
                    f.ray(t.middle, t.facing) + f.ray(t.middle, -t.facing),
                    t.facing,
                )
            }
            None => {
                let c = f.circle().0;
                let x = main_axis(&s.shape.outline);
                let along = |d: DVec2| f.ray(c, d) + f.ray(c, -d);
                let x = if along(x) >= along(x.perp()) {
                    x
                } else {
                    x.perp()
                };
                (dims.0, dims.1, x)
            }
        };
        let mut put = |what, value, need| {
            out.push(Check {
                what,
                value,
                need,
                must: true,
                article: "8.5.6",
            })
        };
        if width.is_finite() {
            put(What::WcWidth, width, r.wc_width);
        }
        let Some(d) = doors.first() else {
            return;
        };
        // without a pan drawn, either end may hold it
        let across = if pan.is_some() {
            d.inward.dot(way) < -0.7
        } else {
            d.inward.dot(way).abs() > 0.7
        };
        let into = d.into == Some(true);
        let need = match (into, across) {
            (false, true) => r.wc_out_opposite,
            (false, false) => r.wc_out_side,
            (true, true) => r.wc_in_opposite,
            (true, false) => r.wc_in_side,
        };
        if length.is_finite() {
            put(What::WcLength, length, need);
        }
        if let Some(t) = pan {
            let before = f.ray(t.front[1], t.facing);
            if before.is_finite() && !into {
                put(What::WcFront, before, r.wc_front_out);
            } else if before.is_finite() && across {
                put(What::WcFront, (before - d.width).max(0.0), r.wc_front_in);
            }
        }
    }

    /// The free space before the kitchen units: to a wall, and to units
    /// facing them.
    fn counters(&self, out: &mut Vec<Check>) {
        let r = self.rules;
        let units: Vec<&Thing> = self
            .mine()
            .filter(|t| t.category == ObjectCategory::Kitchen)
            .collect();
        // the walls of the room and of those it is open to; not the
        // separators between them
        let mut walls: Vec<(DVec2, DVec2)> = vec![];
        for j in std::iter::once(self.i).chain(self.joined()) {
            let sh = &self.spaces[j].shape;
            let open = self.spaces[j].open_sides(self.model);
            for (k, by) in sh.bounded_by.iter().enumerate() {
                if by.is_none_or(|b| !open.contains(&b)) {
                    walls.push((sh.outline[k], sh.outline[(k + 1) % sh.outline.len()]));
                }
            }
        }
        let (mut wall, mut unit) = (f64::INFINITY, f64::INFINITY);
        for (i, u) in units.iter().enumerate() {
            for p in u.front {
                let hit = |a: DVec2, b: DVec2| ray_hits(p, u.facing, a, b);
                let w = walls
                    .iter()
                    .filter_map(|(a, b)| hit(*a, *b))
                    .fold(f64::INFINITY, f64::min);
                // a unit beside a corner looks along the run round it
                let o = units
                    .iter()
                    .enumerate()
                    .filter(|(j, o)| *j != i && o.facing.dot(u.facing).abs() > 0.7)
                    .flat_map(|(_, o)| {
                        (0..4).filter_map(|k| hit(o.outline[k], o.outline[(k + 1) % 4]))
                    })
                    .fold(f64::INFINITY, f64::min);
                if o < w {
                    unit = unit.min(o);
                } else {
                    wall = wall.min(w);
                }
            }
        }
        for (what, value, need) in [
            (What::BeforeCounter, wall, r.counter),
            (What::BetweenCounters, unit, r.counter_facing),
        ] {
            if value.is_finite() {
                out.push(Check {
                    what,
                    value,
                    need,
                    must: true,
                    article: "8.4.8",
                });
            }
        }
    }
}

/// The key the results are kept under.
pub const CALC: &str = "room_sizes";

/// The assessment as results kept on the rooms.
pub fn results(rooms: &[RoomSize], setup: &Setup) -> creabim_core::results::ResultSet {
    use creabim_core::results::{CalcValue as V, ResultSet, Unit};
    let mut out = ResultSet::new(CALC, "Rozmery miestností", "STN 73 4301").with_settings(setup);
    for r in rooms {
        out.put(
            r.id,
            vec![
                V::num("room_height", "Svetlá výška", r.height, Unit::M),
                V::num("room_narrow", "Menší pôdorysný rozmer", r.dims.0, Unit::M),
                V::num("room_long", "Väčší pôdorysný rozmer", r.dims.1, Unit::M),
                V::flag("room_size_ok", "Rozmery vyhovujú", r.faults() == 0),
            ],
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Level, Opening, Transaction, Wall};

    /// Figures shaped as the user's file (the norm's own are licensed and
    /// stay out of the repository).
    fn rules() -> Rules {
        Rules {
            height: 2.5,
            height_attic: 2.3,
            attic_knee: 1.2,
            height_hygiene: 2.2,
            height_kitchen: 2.2,
            sitting_dim: 3.4,
            bed1_dim: 2.1,
            bed2_dim: 2.7,
            depth: 5.5,
            door_width: 0.75,
            door_height: 1.95,
            entry_width: 1.3,
            corridor_width: 0.85,
            entrance_door: 0.95,
            entrance_door_alter: 0.85,
            counter: 1.15,
            counter_facing: 1.05,
            wc_width: 0.95,
            wc_out_opposite: 1.2,
            wc_out_side: 1.45,
            wc_in_opposite: 1.55,
            wc_in_side: 1.65,
            wc_front_out: 0.5,
            wc_front_in: 0.3,
            living_area: 9.0,
            living_area_advised: 11.0,
            only_living_area: 19.0,
            attic_share: 0.33,
            attic_height_share: 0.5,
            bed1_volume: 21.0,
            bed2_volume: 32.0,
            kitchen: 7.0,
            kitchen_dining: 11.0,
            living_kitchen: 21.0,
            a_sitting: 17.0,
            a_sitting_dining: 19.0,
            a_bed1: 11.0,
            a_bed2: 15.0,
            a_child1: 9.0,
            a_child2: 13.0,
            a_bathroom: 3.4,
            a_bathroom_wc: 3.9,
            a_wc: 1.1,
            a_wc_basin: 1.4,
            a_store: 1.6,
            a_wardrobe: 1.6,
        }
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<DVec2> {
        vec![
            DVec2::new(x0, y0),
            DVec2::new(x1, y0),
            DVec2::new(x1, y1),
            DVec2::new(x0, y1),
        ]
    }

    #[test]
    fn the_dimensions_of_a_room_are_its_widest_circle_and_the_way_through_it() {
        let (a, b) = dimensions(&rect(0.0, 0.0, 5.0, 3.2));
        assert!((a - 3.2).abs() < 1e-3 && (b - 5.0).abs() < 1e-3, "{a} {b}");
        // an L: its wide part, not the box round it
        let l = [
            (0.0, 0.0),
            (6.0, 0.0),
            (6.0, 1.0),
            (3.0, 1.0),
            (3.0, 4.0),
            (0.0, 4.0),
        ]
        .map(DVec2::from);
        let (a, b) = dimensions(&l);
        assert!((a - 3.0).abs() < 1e-3 && b < 4.01, "{a} {b}");
        // turned, the same
        let t = DVec2::from_angle(0.4);
        let r: Vec<DVec2> = rect(0.0, 0.0, 5.0, 3.2)
            .iter()
            .map(|p| t.rotate(*p))
            .collect();
        let (a, b) = dimensions(&r);
        assert!((a - 3.2).abs() < 1e-3 && (b - 5.0).abs() < 2e-3, "{a} {b}");
    }

    #[test]
    fn a_corridor_is_as_wide_as_its_narrowest_place_on_the_way() {
        let hall = rect(0.0, 0.0, 6.0, 1.2);
        let ends = [
            (DVec2::new(0.0, 0.6), DVec2::X),
            (DVec2::new(5.5, 1.2), -DVec2::Y),
        ];
        let f = Floor {
            outline: &hall,
            taken: vec![],
        };
        let w = f.passage(&ends).unwrap();
        assert!((w - 1.2).abs() < 1e-6, "{w}");
        // a cupboard half way in it, and one past the last door
        let (cup, far) = (rect(2.0, 0.8, 3.0, 1.2), rect(5.9, 0.0, 6.0, 1.0));
        let f = Floor {
            outline: &hall,
            taken: vec![&cup, &far],
        };
        let w = f.passage(&ends).unwrap();
        assert!((w - 0.8).abs() < 1e-6, "{w}");
        let wall = rect(2.0, -0.1, 3.0, 1.3);
        let f = Floor {
            outline: &hall,
            taken: vec![&wall],
        };
        assert_eq!(f.passage(&ends), Some(0.0));
    }

    /// A storey 2.6 m high: a hall 1.5 m deep the house's whole width of
    /// 5.7 m with the entrance, a bedroom 3.5 × 2.6 m and a WC 1 × 2.6 m
    /// behind it (and a store in what is left), the WC's door turning in
    /// or out.
    fn house(wc_out: bool) -> (Model, [ElementId; 3]) {
        let level = Element::new(
            "1. NP",
            ElementKind::Level(Level {
                elevation: 0.0,
                height: 2.6,
            }),
        );
        let id = level.id;
        let mut tx = Transaction::new("t").insert(level);
        let mut wall = |a: (f64, f64), b: (f64, f64)| {
            let e = Element::new(
                "W",
                ElementKind::Wall(Wall::new(id, a.into(), b.into(), 0.1, 2.6)),
            );
            let w = e.id;
            tx = std::mem::replace(&mut tx, Transaction::new("t")).insert(e);
            w
        };
        // counter-clockwise, the inside to the left
        let front = wall((0.0, 0.0), (5.8, 0.0));
        wall((5.8, 0.0), (5.8, 4.3));
        wall((5.8, 4.3), (0.0, 4.3));
        wall((0.0, 4.3), (0.0, 0.0));
        let mid = wall((0.0, 1.6), (5.8, 1.6));
        wall((3.6, 1.6), (3.6, 4.3));
        wall((4.7, 1.6), (4.7, 4.3));
        let mut door = |host: ElementId, x: f64, w: f64, flip: bool| {
            let o: Opening = serde_json::from_value(serde_json::json!({
                "host": host, "kind": "Door", "offset": x - w / 2.0, "sill": 0.0,
                "width": w + 0.1, "height": 2.02, "flip_facing": flip,
                "door": {"frame": "lining", "leaf": "timber", "nom_width": w, "nom_height": 1.97},
            }))
            .unwrap();
            tx = std::mem::replace(&mut tx, Transaction::new("t"))
                .insert(Element::new("D", ElementKind::Opening(o)));
        };
        door(front, 1.0, 0.9, false);
        door(mid, 1.0, 0.8, false);
        door(mid, 4.1, 0.7, wc_out);
        let rooms = [
            ("Zádverie", 2.0, 0.8),
            ("Spálňa", 2.0, 3.0),
            ("WC", 4.1, 3.0),
        ]
        .map(|(n, x, y)| {
            Element::new(
                n,
                ElementKind::Room(creabim_core::Room::new(id, DVec2::new(x, y))),
            )
        });
        let ids = [rooms[0].id, rooms[1].id, rooms[2].id];
        for r in rooms {
            tx = tx.insert(r);
        }
        let mut m = Model::new();
        tx.apply(&mut m).unwrap();
        (m, ids)
    }

    fn of(all: &[RoomSize], id: ElementId, what: What) -> Check {
        *all.iter()
            .find(|r| r.id == id)
            .unwrap()
            .checks
            .iter()
            .find(|c| c.what == what)
            .unwrap_or_else(|| panic!("{what:?} in {all:#?}"))
    }

    #[test]
    fn a_house_is_measured_room_by_room() {
        let (m, [hall, bed, wc]) = house(true);
        let scene = crate::scene::build_scene(&m);
        let all = check(&m, &scene, &rules(), &Setup::default());
        assert_eq!(all.len(), 3);
        let c = of(&all, hall, What::EntryWidth);
        assert!((c.value - 1.5).abs() < 1e-3 && c.ok(), "{c:?}");
        let c = of(&all, hall, What::EntranceDoor);
        assert!((c.value - 0.9).abs() < 1e-9 && c.fault(), "{c:?}");
        assert!(of(&all, hall, What::EntranceSwing).ok());
        let c = of(&all, hall, What::CorridorWidth);
        assert!((c.value - 1.5).abs() < 1e-6, "{c:?}");
        // the only living room: 3.5 × 2.6 m
        let c = of(&all, bed, What::OnlyRoomArea);
        assert!((c.value - 9.1).abs() < 1e-6 && c.fault(), "{c:?}");
        let c = of(&all, bed, What::Shorter);
        assert!((c.value - 2.6).abs() < 1e-3 && c.ok() && !c.must, "{c:?}");
        assert!(!of(&all, bed, What::ShorterForTwo).ok());
        let c = of(&all, bed, What::DoorHeight);
        assert!((c.value - 1.97).abs() < 1e-9 && c.ok(), "{c:?}");
        assert!((of(&all, bed, What::Height).value - 2.6).abs() < 1e-9);
        // the WC, its door in the short side opening out, or in
        let c = of(&all, wc, What::WcLength);
        assert!((c.value - 2.6).abs() < 1e-3 && c.need == 1.2, "{c:?}");
        let (m, [_, _, wc]) = house(false);
        let all = check(&m, &scene, &rules(), &Setup::default());
        assert_eq!(of(&all, wc, What::WcLength).need, 1.55);
    }

    #[test]
    fn beds_told_and_an_alteration_change_what_is_asked() {
        let (m, [hall, bed, _]) = house(true);
        let scene = crate::scene::build_scene(&m);
        let setup = Setup {
            alteration: true,
            beds: [(bed, 2)].into(),
        };
        let all = check(&m, &scene, &rules(), &setup);
        assert!(of(&all, hall, What::EntranceDoor).ok());
        assert_eq!(of(&all, bed, What::Longer).need, 2.7);
        assert!(!of(&all, bed, What::DoorWidth).must);
        assert_eq!(of(&all, bed, What::AdvisedArea).need, 15.0);
        let kept: Setup = serde_json::from_str(&serde_json::to_string(&setup).unwrap()).unwrap();
        assert_eq!(kept, setup);
    }

    #[test]
    fn under_a_slope_the_full_height_is_asked_over_half_of_what_counts() {
        // a roof from 0.8 m up to 3.8 m over a room 3 m deep
        let o = rect(0.0, 0.0, 4.0, 3.0);
        let at = |x: f64, y: f64| DVec3::new(x, y, 0.8 + y);
        let over = Over(vec![
            ([at(-1.0, -1.0), at(5.0, -1.0), at(5.0, 4.0)], true),
            ([at(-1.0, -1.0), at(5.0, 4.0), at(-1.0, 4.0)], true),
        ]);
        let h = over.heights(&o, 0.0, None, 9.0);
        assert_eq!(h.sloped(), h.cells.len() as f64);
        // counted from 1.3 m (y 0.5), high enough from 2.3 m (y 1.5)
        assert!((h.share(2.3) - 0.6).abs() < 0.01, "{}", h.share(2.3));
        assert!((h.volume() - 4.0 * 3.0 * 2.3).abs() < 0.1, "{}", h.volume());
        // a ceiling under it
        let h = over.heights(&o, 0.0, Some(2.0), 9.0);
        assert!(h.share(2.3) == 0.0 && h.sloped() < h.cells.len() as f64);
    }
}
