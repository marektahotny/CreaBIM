//! Quantity take-off: what the model is made of, measured.
//!
//! Every wall, slab, roof, ceiling, column, beam and footing gives one
//! line per material it is built of (and every door, window, object,
//! stair, railing and mass one line, as pieces, lengths or volumes): a layered element one line for each
//! layer of its assembly (air gaps left out), anything else one line for
//! its own material. Each line has an area (a wall's face less its
//! openings, a slab's or ceiling's plan area, a roof's slope area), a
//! volume, a length for walls, columns, beams and strip footings, and a
//! count.
//!
//! A material can carry a [`Rate`]: a price for each square metre, cubic
//! metre, metre or piece. Totals by material then cost themselves out.
//! Rates are plain numbers in whatever currency the project is priced in.

use crate::{assembly_of, ElementId, ElementKind, FootingKind, LayerFunction, Model};
use serde::{Deserialize, Serialize};

/// What a rate is priced per.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RateUnit {
    /// Per square metre of area.
    #[default]
    Area,
    /// Per cubic metre.
    Volume,
    /// Per metre of length.
    Length,
    /// Per piece.
    Each,
}

impl RateUnit {
    pub const ALL: [RateUnit; 4] = [
        RateUnit::Area,
        RateUnit::Volume,
        RateUnit::Length,
        RateUnit::Each,
    ];

    /// "per m²".
    pub fn label(self) -> &'static str {
        match self {
            RateUnit::Area => "per m²",
            RateUnit::Volume => "per m³",
            RateUnit::Length => "per m",
            RateUnit::Each => "each",
        }
    }

    /// The quantity of `q` this unit prices.
    pub fn of(self, q: &Quantity) -> f64 {
        match self {
            RateUnit::Area => q.area,
            RateUnit::Volume => q.volume,
            RateUnit::Length => q.length,
            RateUnit::Each => q.count as f64,
        }
    }
}

/// A material's price: `amount` for each `per`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rate {
    pub amount: f64,
    #[serde(default)]
    pub per: RateUnit,
}

/// What a take-off's rows are grouped by, outermost first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupBy {
    /// Walls, slabs, roofs...: the line's [`Line::category`].
    Category,
    /// The storey the element stands on.
    Level,
    /// The element's type, or its assembly, or its name.
    Construction,
    /// The material.
    Material,
    /// A renovation's works: demolition, walling up, new
    /// ([`crate::reno::Works`]).
    Works,
}

impl GroupBy {
    pub const ALL: [GroupBy; 5] = [
        GroupBy::Works,
        GroupBy::Category,
        GroupBy::Level,
        GroupBy::Construction,
        GroupBy::Material,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GroupBy::Category => "Element type",
            GroupBy::Level => "Level",
            GroupBy::Construction => "Construction",
            GroupBy::Material => "Material",
            GroupBy::Works => "Renovation works",
        }
    }
}

/// How a take-off table is laid out: its groups, whether it lists every
/// element's layer on a row of its own, and the column its rows sort by.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// The groups, outermost first; `None` groups by element type (walls,
    /// slabs...), an empty list not at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Vec<GroupBy>>,
    /// A row for each layer of each element, instead of a row for each
    /// material (and thickness) in a group.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub detail: bool,
    /// The heading of the column the rows in a group sort by; none keeps
    /// the order they come in (layer by layer, element by element).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub descending: bool,
}

impl Layout {
    pub fn is_default(&self) -> bool {
        *self == Layout::default()
    }

    /// The groups in effect; `by_level` is the older switch that put each
    /// level's materials under a heading.
    pub fn groups(&self, by_level: bool) -> Vec<GroupBy> {
        match &self.group {
            Some(g) => g.clone(),
            None if by_level => vec![GroupBy::Level, GroupBy::Category],
            None => vec![GroupBy::Category],
        }
    }
}

/// The order element categories are listed in: as a house is built.
pub const CATEGORY_ORDER: [&str; 35] = [
    "Openings cut",
    "Walled-up openings",
    "Backfill",
    "Footings",
    "Retaining walls",
    "Foundation slabs",
    "Reinforcement",
    "Walls",
    "Pre-walls",
    "Plinths",
    "Columns",
    "Beams",
    "Lintels",
    "Slabs",
    "Stairs",
    "Ramps",
    "Elevators",
    "Escalators",
    "Chimneys",
    "Roofs",
    "Ceilings",
    "Railings",
    "Doors",
    "Door pockets",
    "Windows",
    "Thresholds",
    "Outer sills",
    "Inner sills",
    "Penetrations",
    "Tiling",
    "Objects",
    "Masses",
    "Paved areas",
    "Fences",
    "Sheet-metal items",
];

/// Measured amounts, in metres, square metres and cubic metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quantity {
    pub area: f64,
    pub volume: f64,
    pub length: f64,
    pub count: usize,
}

impl Quantity {
    fn add(&mut self, o: &Quantity) {
        self.area += o.area;
        self.volume += o.volume;
        self.length += o.length;
        self.count += o.count;
    }
}

/// One material of one element.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub element: ElementId,
    /// "Walls", "Slabs", "Roofs", "Ceilings", "Columns", "Beams", "Footings",
    /// "Doors", "Windows", "Outer sills", "Inner sills", "Objects", "Stairs",
    /// "Railings", "Masses", "Plinths", "Tiling" (measured only).
    pub category: &'static str,
    pub level: Option<ElementId>,
    pub material: Option<ElementId>,
    /// The layer of the element's assembly, counted from its exterior
    /// face or top, and what it does; `None` for an element of one
    /// material.
    pub layer: Option<(usize, LayerFunction)>,
    /// Thickness of the layer, or of the element, metres.
    pub thickness: f64,
    pub quantity: Quantity,
    /// A door's or window's perimeter, m (0 for anything else).
    pub perimeter: f64,
    /// What the line is listed as when it is not by its material: a
    /// window sill by its kind and size.
    pub label: Option<String>,
}

impl Line {
    /// The pieces this line lists on its own: a fence's posts, blocks,
    /// slabs and boards are as many as they are, however few fences they
    /// stand in. `None` for a line that counts the elements it is in.
    pub fn own_pieces(&self) -> Option<usize> {
        // (a pre-wall's screws and fixings too)
        let fixings = self.category == "Pre-walls" && self.quantity.count > 0;
        (fixings || self.category == "Fences" && self.label.is_some())
            .then_some(self.quantity.count)
    }
}

/// A lintel's line as the take-off lists it (George 2026-11-25): its
/// type, width × height × length and how many lintels (openings) of it
/// there are, its pieces counted by the line: `PORFIX NP 1800/100 –
/// 100 × 250 × 1800 mm (2 lintels)`; an RC lintel with the insulation in
/// its formwork.
fn lintel_label(model: &Model, e: &crate::Element) -> Option<String> {
    let ElementKind::Beam(b) = &e.kind else {
        return None;
    };
    let l = b.lintel.as_ref()?;
    let size = format!(
        "{:.0} × {:.0} × {:.0} mm",
        b.width * 1000.0,
        b.depth * 1000.0,
        b.length() * 1000.0
    );
    if l.cast.is_some() {
        return Some(format!(
            "{} – {size}{}",
            crate::masonry::RC_LINTEL,
            crate::masonry::insulation_note(model, e.id)
        ));
    }
    let p = crate::masonry::product(&l.product)?;
    // the openings lintels of this product lie over
    let mut openings: Vec<ElementId> = vec![];
    for x in model.iter() {
        if let ElementKind::Beam(o) = &x.kind {
            if let Some(ol) = &o.lintel {
                if ol.product == l.product {
                    let key = ol.opening.unwrap_or(x.id);
                    if !openings.contains(&key) {
                        openings.push(key);
                    }
                }
            }
        }
    }
    Some(format!(
        "{} {} – {size} ({})",
        p.family.maker(),
        p.name,
        crate::words::tr("{} lintels").replace("{}", &openings.len().to_string())
    ))
}

/// What the pockets of the sliding doors in wall `id` take out of it.
fn pocket_voids(model: &Model, id: ElementId, w: &crate::Wall) -> Vec<crate::sliding::Void> {
    model
        .dependents(id)
        .into_iter()
        .filter_map(|d| match &model.get(d)?.kind {
            ElementKind::Opening(o) => Some(o.pocket_voids(w)),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The measure of the whole element (its category, level, quantity and
/// thickness) as its sizes give it.
fn measured(
    model: &Model,
    e: &crate::Element,
    strips: &std::collections::HashMap<ElementId, Vec<Vec<glam::DVec2>>>,
    joins: &std::collections::HashMap<ElementId, crate::WallEnds>,
) -> Option<(&'static str, ElementId, Quantity, f64)> {
    Some(match &e.kind {
        ElementKind::Wall(w) => {
            let openings: f64 = model
                .dependents(e.id)
                .into_iter()
                .filter_map(|d| match &model.get(d)?.kind {
                    ElementKind::Opening(o) if !o.is_niche() => Some(o.area()),
                    _ => None,
                })
                .sum();
            // a niche takes its own volume out, the face left whole
            let niches: f64 = model
                .dependents(e.id)
                .into_iter()
                .filter_map(|d| match &model.get(d)?.kind {
                    ElementKind::Opening(o) if o.is_niche() => {
                        Some(o.width * o.height * o.niche_depth_in(w))
                    }
                    _ => None,
                })
                .sum();
            // and so does a sliding door's pocket
            let niches = niches
                + pocket_voids(model, e.id, w)
                    .iter()
                    .map(crate::sliding::Void::volume)
                    .sum::<f64>();
            // measured on its joined footprint, so where two walls meet
            // the corner is counted once (A7-13)
            let along = joins
                .get(&e.id)
                .map(|ends| crate::polygon::signed_area2(&ends.footprint(w)).abs() / 2.0)
                .filter(|a| *a > 0.0 && w.thickness > 0.0)
                .map_or(w.length(), |a| a / w.thickness);
            let area = (along * w.height * crate::wallshape::area_factor(w) - openings).max(0.0);
            (
                "Walls",
                w.level,
                Quantity {
                    area,
                    volume: (area * w.thickness * crate::wallshape::thickness_factor(w) - niches)
                        .max(0.0),
                    length: w.length(),
                    count: 1,
                },
                w.thickness,
            )
        }
        ElementKind::Slab(s) => {
            // a sloped slab's area along its slope
            let area = s.sloped_area();
            (
                match crate::slab::kind_of(model, s) {
                    crate::SlabKind::Foundation | crate::SlabKind::Base => "Foundation slabs",
                    crate::SlabKind::Floor => "Slabs",
                },
                s.level,
                Quantity {
                    area,
                    volume: area * s.thickness,
                    length: 0.0,
                    count: 1,
                },
                s.thickness,
            )
        }
        ElementKind::Roof(r) => {
            // each face's plan area, tilted up its slope
            let faces = r.faces();
            let tilt = |f: &crate::members::RoofFace| (1.0 + f.g.length_squared()).sqrt();
            let mut area: f64 = faces
                .iter()
                .map(|f| crate::polygon::signed_area2(&f.outline).abs() / 2.0 * tilt(f))
                .sum();
            // less the openings its dormers stand in
            for h in crate::dormer::roof_holes(model, e.id) {
                let c = h.iter().copied().sum::<glam::DVec2>() / h.len().max(1) as f64;
                if let Some(f) = faces
                    .iter()
                    .find(|f| crate::polygon::contains(&f.outline, c))
                {
                    area -= crate::polygon::signed_area2(&h).abs() / 2.0 * tilt(f);
                }
            }
            let area = area.max(0.0);
            (
                "Roofs",
                r.level,
                Quantity {
                    area,
                    volume: area * r.thickness,
                    length: 0.0,
                    count: 1,
                },
                r.thickness,
            )
        }
        ElementKind::Ceiling(c) => {
            let outline = c.outline(model).unwrap_or_default();
            let area = crate::polygon::signed_area2(&outline).abs() / 2.0;
            (
                "Ceilings",
                c.level,
                Quantity {
                    area,
                    volume: area * c.thickness,
                    length: 0.0,
                    count: 1,
                },
                c.thickness,
            )
        }
        // a truss roof's soffit (podhľad strechy): its outer face
        ElementKind::Soffit(so) => {
            let size = crate::soffit::takeoff(model, so);
            let t = so.total(model);
            (
                "Ceilings",
                so.level,
                Quantity {
                    area: size.area,
                    volume: size.area * t,
                    length: size.length,
                    count: 1,
                },
                t,
            )
        }
        ElementKind::Column(c) => {
            let height = c.height_in(model);
            // a board of insulation or render round a column: its face
            let area = match (c.piece, c.profile) {
                (Some(p), crate::Profile::Rectangle { width, depth }) => {
                    (if p.side % 2 == 0 { width } else { depth }) * height
                }
                _ => 0.0,
            };
            (
                "Columns",
                c.level,
                Quantity {
                    area,
                    volume: c.profile.area() * height,
                    length: height,
                    count: 1,
                },
                0.0,
            )
        }
        ElementKind::Beam(b) => (
            if b.lintel.is_some() {
                "Lintels"
            } else {
                "Beams"
            },
            b.level,
            Quantity {
                // a board of insulation or render along a beam: its face
                area: b.piece.map_or(0.0, |p| {
                    b.length() * if p.side < 2 { b.depth } else { b.width }
                }),
                volume: b.width * b.depth * b.length(),
                length: b.length(),
                count: 1,
            },
            0.0,
        ),
        ElementKind::Footing(f) => {
            let (area, length) = match f.kind {
                // its outline as joined: corners and overlaps counted once (A7-12)
                FootingKind::Strip => {
                    let (a, b) = f.line(model);
                    let area = strips
                        .get(&e.id)
                        .map(|ps| {
                            ps.iter()
                                .map(|p| crate::polygon::signed_area2(p).abs() / 2.0)
                                .sum()
                        })
                        .unwrap_or(a.distance(b) * f.width);
                    (area, a.distance(b))
                }
                FootingKind::Pad | FootingKind::Pile => (
                    crate::polygon::signed_area2(&f.pad_outline(model)).abs() / 2.0,
                    0.0,
                ),
            };
            (
                "Footings",
                f.level,
                Quantity {
                    area,
                    volume: area * f.thickness,
                    length,
                    count: 1,
                },
                f.thickness,
            )
        }
        // doors and windows: pieces, with their size as area (A7-13)
        ElementKind::Opening(o) if o.is_joinery() => {
            let Some(ElementKind::Wall(host)) = model.get(o.host).map(|h| &h.kind) else {
                return None;
            };
            (
                if o.kind == crate::OpeningKind::Door {
                    "Doors"
                } else {
                    "Windows"
                },
                host.level,
                Quantity {
                    area: o.area(),
                    volume: 0.0,
                    length: 0.0,
                    count: 1,
                },
                0.0,
            )
        }
        // a roof window: pieces of its kind and size, the frame's size
        // as area
        ElementKind::RoofWindow(w) => (
            "Windows",
            w.level,
            Quantity {
                area: w.width * w.length,
                volume: 0.0,
                length: 0.0,
                count: 1,
            },
            0.0,
        ),
        // furniture and fixtures: pieces
        ElementKind::Object(o) => (
            "Objects",
            o.level,
            Quantity {
                count: 1,
                ..Default::default()
            },
            0.0,
        ),
        // a ramp: its length with its landings, its area and its concrete
        ElementKind::Stair(st) if st.ramp.is_some() => {
            let (length, area, volume) = st.ramp_quantities(st.rise(model));
            (
                "Ramps",
                st.level,
                Quantity {
                    area,
                    volume,
                    length,
                    count: 1,
                },
                st.waist,
            )
        }
        // a stair: its run along the flights and its concrete, the waist
        // slab plus the steps' triangles (an estimate, as a builder's)
        ElementKind::Stair(st) => {
            let rise = st.rise(model);
            let layout = st.layout(rise);
            let n = layout.risers as f64;
            let going = (n - 1.0).max(0.0) * st.tread;
            let slope = (going * going + rise * rise).sqrt();
            let mut volume = st.width * (st.waist * slope + 0.5 * layout.riser * st.tread * n);
            let (mut area, mut going) = (st.width * going, going);
            // drawn steps: their own outlines
            if let Some(d) = &st.drawn {
                let sp = st.step_plan(rise);
                let k = (1.0 + (sp.riser / sp.going.max(1e-6)).powi(2)).sqrt();
                (area, volume) = (0.0, 0.0);
                for (i, t) in sp.treads.iter().enumerate() {
                    let a = crate::polygon::signed_area2(t).abs() / 2.0;
                    area += a;
                    // a landing is a level slab
                    volume += if d.treads.get(i).is_some_and(|t| t.landing) {
                        a * st.waist
                    } else {
                        a * (st.waist * k + 0.5 * sp.riser)
                    };
                }
                going = sp.walk.windows(2).map(|w| w[0].distance(w[1])).sum();
            }
            (
                "Stairs",
                st.level,
                Quantity {
                    area,
                    volume,
                    length: going,
                    count: 1,
                },
                st.waist,
            )
        }
        // a lift: a piece, with what its own shaft's walls take
        ElementKind::Lift(l) => (
            "Elevators",
            l.level,
            Quantity {
                volume: l.shaft_volume(model),
                count: 1,
                ..Default::default()
            },
            0.0,
        ),
        // a retaining wall with its footing: the stem's front face and all
        // its concrete
        ElementKind::RetainingWall(w) => {
            let q = w.quantities(model);
            (
                "Retaining walls",
                w.level,
                Quantity {
                    area: q.face,
                    volume: q.volume,
                    length: q.length,
                    count: 1,
                },
                w.thickness,
            )
        }
        // a fence as a whole; its parts are lines of their own
        // (fence_lines)
        ElementKind::Fence(f) => {
            let length = f.layout(model).length;
            (
                "Fences",
                f.level,
                Quantity {
                    area: length * f.top(),
                    length,
                    count: 1,
                    ..Default::default()
                },
                0.0,
            )
        }
        // an escalator: a piece, as long as it is
        ElementKind::Escalator(x) => (
            "Escalators",
            x.level,
            Quantity {
                length: x.layout(model).length,
                count: 1,
                ..Default::default()
            },
            0.0,
        ),
        // a railing: its length
        ElementKind::Railing(r) => {
            let path = r.path_in(model);
            let length: f64 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
            (
                "Railings",
                r.level,
                Quantity {
                    length,
                    count: 1,
                    ..Default::default()
                },
                0.0,
            )
        }
        // a Schiedel chimney: its height, as the maker prices it per
        // running metre, and its solid between the flue and the outside
        ElementKind::Part(p) if p.chimney.is_some() && !p.void => {
            let crate::parts::Form::Extrusion {
                outline,
                holes,
                height,
                ..
            } = &p.form
            else {
                return None;
            };
            let area = (crate::polygon::signed_area2(outline).abs() / 2.0)
                - holes
                    .iter()
                    .map(|h| crate::polygon::signed_area2(h).abs() / 2.0)
                    .sum::<f64>();
            (
                "Chimneys",
                p.level,
                Quantity {
                    length: *height,
                    volume: area * height,
                    count: 1,
                    ..Default::default()
                },
                0.0,
            )
        }
        // a mass: its volume as modelled, modifiers and scale included
        ElementKind::FreeMesh(m) => {
            // a neighbour's house is nothing of ours to build
            if m.context {
                return None;
            }
            let level = m.level?;
            let volume = m.evaluated().mesh.volume().abs() * m.scale.powi(3);
            (
                "Masses",
                level,
                Quantity {
                    volume,
                    count: 1,
                    ..Default::default()
                },
                0.0,
            )
        }
        _ => return None,
    })
}

/// The quantity `e`'s sizes give, of the whole element.
pub fn whole_of(model: &Model, e: &crate::Element) -> Option<Quantity> {
    let strips = crate::footing::strip_outlines(model);
    measured(model, e, &strips, &crate::wall_joins(model)).map(|m| m.2)
}

/// Every take-off line of the model, element by element in model order.
pub fn lines(model: &Model) -> Vec<Line> {
    let mut out = Vec::new();
    // strip footings and wall ends as joined, worked out once
    let strips = crate::footing::strip_outlines(model);
    let joins = crate::wall_joins(model);
    for e in model.iter() {
        // VELOX boards are listed as boards and clips (velox_lines)
        if formwork_of(model, e).is_some() {
            continue;
        }
        if matches!(e.kind, ElementKind::Fence(_)) && e.free.is_none() {
            continue;
        }
        // the measure of the whole element and its thickness
        let Some((category, level, mut whole, mut thickness)) = measured(model, e, &strips, &joins)
        else {
            continue;
        };
        // a free form is measured by its body
        let mut fill = 1.0;
        if let Some(q) = crate::freeform::quantity(model, e) {
            whole = q;
            if let (Some(t), Some(was)) = (
                crate::freeform::thickness(e),
                crate::freeform::plate_thickness(e),
            ) {
                fill = t / was.max(1e-9);
                thickness = t;
            }
        }
        let layered = match &e.kind {
            ElementKind::Wall(_) | ElementKind::Slab(_) | ElementKind::Roof(_) => {
                assembly_of(model, e)
            }
            _ => None,
        };
        if let Some((_, asm)) = layered {
            // what the doors' pockets take out of each layer: its volume,
            // and its area where they take the whole of it
            let pockets = match &e.kind {
                ElementKind::Wall(w) if e.free.is_none() => pocket_voids(model, e.id, w),
                _ => vec![],
            };
            let bands = match &e.kind {
                ElementKind::Wall(w) if !pockets.is_empty() => crate::assembly::wall_bands(asm, w),
                _ => vec![],
            };
            // a tapering wall's core is what gets thinner
            let core = match &e.kind {
                ElementKind::Wall(w) if e.free.is_none() => {
                    let (lo, hi) = crate::walls::core_span(model, w);
                    let less = w.thickness * (1.0 - crate::wallshape::thickness_factor(w));
                    1.0 - less / (hi - lo).abs().max(1e-9)
                }
                _ => 1.0,
            };
            for (i, l) in asm.layers.iter().enumerate() {
                let core = if asm.is_core(i) { core } else { 1.0 };
                if l.function == LayerFunction::AirGap && l.material.is_none() {
                    continue;
                }
                let (mut less_area, mut less_volume) = (0.0, 0.0);
                if let Some(b) = bands.get(i) {
                    for v in &pockets {
                        let face = (v.u.1 - v.u.0) * (v.v.1 - v.v.0);
                        let deep = (v.s.1.min(b.s1) - v.s.0.max(b.s0)).max(0.0);
                        less_volume += face * deep;
                        if deep > 0.5 * (b.s1 - b.s0) {
                            less_area += face;
                        }
                    }
                }
                out.push(Line {
                    element: e.id,
                    category,
                    level: Some(level),
                    material: l.material,
                    layer: Some((i, l.function)),
                    thickness: l.thickness * core,
                    quantity: Quantity {
                        area: (whole.area - less_area).max(0.0),
                        volume: (whole.area * l.thickness * fill * core - less_volume).max(0.0),
                        ..whole
                    },
                    perimeter: 0.0,
                    label: None,
                });
            }
        } else {
            out.push(Line {
                element: e.id,
                category,
                level: Some(level),
                material: crate::material_of(model, e).map(|(m, _)| m.id),
                layer: None,
                thickness,
                quantity: whole,
                perimeter: match &e.kind {
                    ElementKind::Opening(o) => o.perimeter(),
                    ElementKind::RoofWindow(w) => 2.0 * (w.width + w.length),
                    _ => 0.0,
                },
                label: lintel_label(model, e).or_else(|| match &e.kind {
                    ElementKind::Part(p) => p.chimney.map(|c| c.label()),
                    ElementKind::RoofWindow(w) => Some(crate::roofwindow::takeoff_label(model, w)),
                    _ => None,
                }),
            });
        }
    }
    // the pockets sliding doors go into, by what they are built into and
    // their size
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        let Some(label) = crate::sliding::pocket_label(o) else {
            continue;
        };
        out.push(Line {
            element: e.id,
            category: "Door pockets",
            level: match model.get(o.host).map(|h| &h.kind) {
                Some(ElementKind::Wall(w)) => Some(w.level),
                _ => None,
            },
            material: None,
            layer: None,
            thickness: 0.0,
            quantity: Quantity {
                count: 1,
                ..Default::default()
            },
            perimeter: 0.0,
            label: Some(label),
        });
    }
    // door thresholds: pieces of a material and size, as long as the
    // clear width between the jambs and as deep as the frame
    for e in model.iter() {
        let ElementKind::Opening(o) = &e.kind else {
            continue;
        };
        if o.kind != crate::OpeningKind::Door || !o.threshold {
            continue;
        }
        let Some(host) = model.get(o.host) else {
            continue;
        };
        let ElementKind::Wall(w) = &host.kind else {
            continue;
        };
        let asm = assembly_of(model, host).map(|x| x.1);
        let frame = o.frame.fitted(o.width, o.height, w.thickness);
        let (a0, a1) = o.frame_span(w, asm, frame.depth);
        let mm = |v: f64| (v * 1000.0).round();
        let depth = mm(a1 - a0) / 1000.0;
        let length = mm(o.width - 2.0 * crate::joinery::frame_width(o)) / 1000.0;
        let kind = o
            .threshold_material
            .and_then(|m| model.get(m))
            .map(|m| crate::words::tr(&m.name));
        let label = format!(
            "{}{} {} {} × {} {} mm",
            crate::words::tr("Threshold"),
            kind.map_or(String::new(), |k| format!(", {k}")),
            crate::words::tr("w."),
            mm(depth),
            crate::words::tr("l."),
            mm(length)
        );
        out.push(Line {
            element: e.id,
            category: "Thresholds",
            level: Some(w.level),
            material: o.threshold_material,
            layer: None,
            thickness: 0.0,
            quantity: Quantity {
                area: length * depth,
                length,
                count: 1,
                ..Default::default()
            },
            perimeter: 0.0,
            label: Some(label),
        });
    }
    // window sills, outer (sheet metal) and inner (boards): pieces of a
    // size, listed by kind and size
    for (outer, category) in [(true, "Outer sills"), (false, "Inner sills")] {
        let all = if outer {
            crate::joinery::outer_sills(model)
        } else {
            crate::joinery::inner_sills(model)
        };
        for s in all {
            let mm = |v: f64| (v * 1000.0).round() as i64;
            // its size: width (across the wall) × length, mm
            let label = format!(
                "{} {} {} × {} {} mm",
                crate::words::tr(if outer { "Outer sill" } else { "Inner sill" }),
                crate::words::tr("w."),
                mm(s.depth),
                crate::words::tr("l."),
                mm(s.length)
            );
            for w in &s.windows {
                let level = match model.get(*w).map(|e| &e.kind) {
                    Some(ElementKind::Opening(o)) => match model.get(o.host).map(|h| &h.kind) {
                        Some(ElementKind::Wall(h)) => Some(h.level),
                        _ => None,
                    },
                    _ => None,
                };
                out.push(Line {
                    element: *w,
                    category,
                    level,
                    material: None,
                    layer: None,
                    thickness: 0.0,
                    quantity: Quantity {
                        area: s.length * s.depth,
                        length: s.length,
                        count: 1,
                        ..Default::default()
                    },
                    perimeter: 0.0,
                    label: Some(label.clone()),
                });
            }
        }
    }
    // the rooms' wall tiling, and apart from it the tiles on the window
    // reveals it runs past (George 2026-11-24)
    for e in model.iter() {
        let ElementKind::Room(r) = &e.kind else {
            continue;
        };
        if r.tilings().next().is_none() {
            continue;
        }
        let Some(shape) = crate::room::shape_of(model, r) else {
            continue;
        };
        for t in r.tilings() {
            let name = if t.name.trim().is_empty() {
                crate::words::tr("Wall tiling")
            } else {
                t.name.trim().to_string()
            };
            let walls: f64 = crate::room::tiling_panels_of(model, &shape, t)
                .iter()
                .map(|p| p.a.distance(p.b) * (p.z1 - p.z0))
                .sum();
            let reveals: f64 = crate::room::tiling_reveals(model, &shape, t)
                .iter()
                .map(|v| v.area())
                .sum();
            let line = |label: String, area: f64| Line {
                element: e.id,
                category: "Tiling",
                level: Some(r.level),
                material: None,
                layer: None,
                thickness: 0.0,
                quantity: Quantity {
                    area,
                    count: 1,
                    ..Default::default()
                },
                perimeter: 0.0,
                label: Some(label),
            };
            if walls > 1e-6 {
                out.push(line(name.clone(), walls));
            }
            if reveals > 1e-6 {
                out.push(line(
                    format!("{name} – {}", crate::words::tr("window reveals")),
                    reveals,
                ));
            }
        }
    }
    out.extend(kari_lines(model));
    if let Some(f) = REBAR_LINES.get() {
        out.extend(f(model));
    }
    out.extend(velox_lines(model));
    let dry = drywall_lines(model, &out);
    out.extend(dry);
    out.extend(crate::prewall::lines(model));
    out.extend(grid_lines(model));
    out.extend(paving_lines(model));
    out.extend(sheet_metal_lines(model));
    out.extend(fence_lines(model));
    out
}

/// What the fences are made of (George 2026-12-25): their posts, blocks,
/// plates, panels, boards and gates by size, and their footings' concrete.
fn fence_lines(model: &Model) -> Vec<Line> {
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Fence(f) = &e.kind else {
            continue;
        };
        if e.free.is_some() {
            continue;
        }
        out.extend(f.bill(model).into_iter().map(|i| Line {
            element: e.id,
            category: "Fences",
            level: Some(f.level),
            material: None,
            layer: None,
            thickness: 0.0,
            quantity: Quantity {
                area: i.area,
                volume: i.volume,
                length: i.length,
                count: i.count,
            },
            perimeter: 0.0,
            label: Some(i.label),
        }));
    }
    out
}

/// The table of sheet-metal items as take-off lines: each row its
/// length and its sheet, developed width × length (George 2026-12-17:
/// a developed width typed by hand must count in the material).
fn sheet_metal_lines(model: &Model) -> Vec<Line> {
    crate::flashing::rows(model)
        .into_iter()
        .filter_map(|r| {
            let element = *r.members.first()?;
            let label = if r.developed_mm > 0.0 {
                format!(
                    "{} {}, {} {} mm",
                    r.mark,
                    r.description,
                    crate::words::tr("r. w."),
                    crate::flashing::num(r.developed_mm)
                )
            } else {
                format!("{} {}", r.mark, r.description)
            };
            Some(Line {
                element,
                category: "Sheet-metal items",
                level: None,
                material: None,
                layer: None,
                thickness: 0.0,
                quantity: Quantity {
                    area: r.developed_mm / 1000.0 * r.length,
                    length: r.length,
                    count: r.pieces.unwrap_or(r.members.len()),
                    ..Default::default()
                },
                perimeter: 0.0,
                label: Some(label),
            })
        })
        .collect()
}

/// The hard landscape areas (George 2026-12-03): an area of a maker's
/// build-up a line for each layer (its area and volume), the sand in its
/// joints and the compacted ground under it by the area; any other area
/// one line of its material.
pub fn paving_lines(model: &Model) -> Vec<Line> {
    use crate::site::SiteForm;
    let mut out = vec![];
    for e in model.iter() {
        let ElementKind::Site(s) = &e.kind else {
            continue;
        };
        let SiteForm::Area {
            boundary,
            holes,
            thickness,
            layers,
            buildup,
            ..
        } = &s.form
        else {
            continue;
        };
        let a = |p: &[glam::DVec2]| crate::polygon::signed_area2(p).abs() / 2.0;
        let area = (a(boundary) - holes.iter().map(|h| a(h)).sum::<f64>()).max(0.0);
        let line = |layer: Option<(usize, LayerFunction)>, t: f64, label: Option<String>| Line {
            element: e.id,
            category: "Paved areas",
            level: Some(s.level),
            material: if layers.is_empty() { s.material } else { None },
            layer,
            thickness: t,
            quantity: Quantity {
                area,
                volume: area * t,
                ..Default::default()
            },
            perimeter: 0.0,
            label,
        };
        if layers.is_empty() {
            out.push(line(None, *thickness, None));
            continue;
        }
        let mm = |t: f64| format!("{:.0} mm", t * 1000.0);
        for (i, l) in layers.iter().enumerate() {
            let f = if i == 0 {
                LayerFunction::Finish
            } else {
                LayerFunction::Substrate
            };
            // a coat sprayed between layers has no thickness of its own
            let label = if l.thickness > 0.0 {
                format!("{} – {}", crate::words::tr(&l.name), mm(l.thickness))
            } else {
                crate::words::tr(&l.name)
            };
            out.push(line(Some((i, f)), l.thickness, Some(label)));
        }
        // the joints of paving, and what it all lies on, as its source
        // says (PREMAC by default)
        let b = crate::paving::buildup(buildup);
        let joints = b.is_none_or(|b| b.joints);
        let under = b.map_or(crate::paving::SUBGRADE, |b| b.subgrade);
        for what in joints
            .then_some(crate::paving::JOINTS)
            .into_iter()
            .chain([under])
        {
            let mut x = line(None, 0.0, Some(crate::words::tr(what)));
            x.quantity.volume = 0.0;
            out.push(x);
        }
    }
    out
}

/// The VELOX formwork board `e` is part of, and its host.
fn formwork_of<'a>(
    model: &'a Model,
    e: &crate::Element,
) -> Option<(&'a crate::Element, &'a crate::wrap::Formwork)> {
    let p = crate::wrap::piece_of(e)?;
    let h = model.get(p.host)?;
    match &h.kind {
        ElementKind::Beam(b) => b.wrap.as_ref()?.formwork.as_ref().map(|f| (h, f)),
        _ => None,
    }
}

/// VELOX ring-beam formwork (George 2026-11-27) as the maker sells it,
/// a line each for a storey's boards of one kind and its clips: boards
/// 2 m long, rounded up, and sets of clips for 2 m each (HB of 5 pcs
/// one-sided, AB + ES of 10 pcs two-sided), as long as the masonry is
/// wide (brochure *Debnenie vencov*, SKBVA5/11.24/4.0).
pub fn velox_lines(model: &Model) -> Vec<Line> {
    use crate::velox;
    // (category, level, label, clips) → (first element, length)
    type Key = (&'static str, ElementId, String, bool);
    let mut sums: Vec<(Key, ElementId, f64)> = vec![];
    let mut put = |key: Key, id: ElementId, len: f64| match sums.iter_mut().find(|s| s.0 == key) {
        Some(s) => s.2 += len,
        None => sums.push((key, id, len)),
    };
    for e in model.iter() {
        let ElementKind::Beam(b) = &e.kind else {
            continue;
        };
        let Some(f) = b.wrap.as_ref().and_then(|w| w.formwork.as_ref()) else {
            continue;
        };
        if b.piece.is_some() {
            continue;
        }
        let category = if b.lintel.is_some() {
            "Lintels"
        } else {
            "Beams"
        };
        // the board along the exterior side runs over the corners
        let along = |side: usize| {
            model
                .iter()
                .find_map(|x| match &x.kind {
                    ElementKind::Beam(p)
                        if p.piece.is_some_and(|q| {
                            q.host == e.id && q.side as usize == side && !q.plaster
                        }) =>
                    {
                        Some(p.length())
                    }
                    _ => None,
                })
                .unwrap_or(b.length())
        };
        let board = |p: &velox::Board| {
            crate::words::tr("{maker} {name} – {t} × {h} × {l} mm")
                .replace("{maker}", velox::MAKER)
                .replace("{name}", p.short())
                .replace("{t}", &format!("{:.0}", p.thickness() * 1000.0))
                .replace("{h}", &format!("{:.0}", p.height * 1000.0))
                .replace("{l}", &format!("{:.0}", p.length * 1000.0))
        };
        let ext = along(f.ext as usize);
        put((category, b.level, board(f.product()), false), e.id, ext);
        if f.two_sided {
            put(
                (category, b.level, board(&velox::WSC), false),
                e.id,
                along(f.inner()),
            );
        }
        // the clips as long as the masonry is wide
        let wall = match category {
            "Beams" => crate::masonry::ring_core_width(model, b),
            _ => crate::masonry::lintel_core_width(model, b),
        };
        let clips = crate::words::tr(if f.two_sided {
            "{maker} clips AB + ES, masonry {w} mm (sets of {n} pcs)"
        } else {
            "{maker} clips HB, masonry {w} mm (sets of {n} pcs)"
        })
        .replace("{maker}", velox::MAKER)
        .replace(
            "{w}",
            &wall.map_or("?".into(), |w| format!("{:.0}", w * 1000.0)),
        )
        .replace(
            "{n}",
            &(if f.two_sided {
                velox::AB_ES_SET
            } else {
                velox::HB_SET
            })
            .to_string(),
        );
        put((category, b.level, clips, true), e.id, b.length());
    }
    sums.into_iter()
        .map(|((category, level, label, clips), element, len)| {
            let per = if clips {
                velox::CLIP_SET_LENGTH
            } else {
                velox::WSC.length
            };
            let n = (len / per - 1e-6).ceil().max(0.0) as usize;
            let unit = crate::words::tr(if clips { "{n} sets" } else { "{n} pcs" })
                .replace("{n}", &n.to_string());
            Line {
                element,
                category,
                level: Some(level),
                material: None,
                layer: None,
                thickness: 0.0,
                quantity: Quantity {
                    length: len,
                    count: n,
                    ..Default::default()
                },
                perimeter: 0.0,
                label: Some(format!("{unit} – {label}")),
            }
        })
        .collect()
}

/// A drywall system's parts (George 2026-12-09): profiles, screws,
/// tapes, joint compound, fixings and seals, as much as the maker's
/// calculator gives per m² of wall ([`crate::drywall::Part`]), for the
/// area of the walls of the system on a storey (their first layer's,
/// openings left out), waste not counted.
pub fn drywall_lines(model: &Model, walls: &[Line]) -> Vec<Line> {
    // (level, system) → (first wall, m²)
    type Key = (Option<ElementId>, &'static crate::drywall::System);
    let mut sums: Vec<(Key, ElementId, f64)> = vec![];
    for l in walls {
        if l.category != "Walls" || l.layer.map(|x| x.0) != Some(0) || l.label.is_some() {
            continue;
        }
        let Some(e) = model.get(l.element) else {
            continue;
        };
        let Some((_, a)) = crate::assembly::assembly_of(model, e) else {
            continue;
        };
        let Some(sys) = a.drywall.as_deref().and_then(crate::drywall::system) else {
            continue;
        };
        let key = (l.level, sys);
        match sums
            .iter_mut()
            .find(|s| s.0 .0 == key.0 && std::ptr::eq(s.0 .1, sys))
        {
            Some(s) => s.2 += l.quantity.area,
            None => sums.push((key, l.element, l.quantity.area)),
        }
    }
    let mut out = vec![];
    for ((level, sys), element, area) in sums {
        for part in &sys.parts {
            let amount = part.1 * area;
            let mut q = Quantity::default();
            // pieces counted whole, the rest in the unit the Rigips
            // calculator measures it in (m of profile and tape, kg or l
            // of compound: those only in the line's text, as the ceiling
            // grid's kilograms)
            let unit = part.3.as_str();
            let shown = match unit {
                "ks" => {
                    q.count = (amount - 1e-6).ceil().max(0.0) as usize;
                    q.count.to_string()
                }
                "bm" => {
                    q.length = amount;
                    format!("{:.1}", amount).replace('.', ",")
                }
                // m² of a board the system names (an added strip) stays
                // out of the walls' areas
                "m2" => format!("{:.2}", amount).replace('.', ","),
                _ => format!("{:.1}", amount).replace('.', ","),
            };
            out.push(Line {
                element,
                category: "Walls",
                level,
                material: None,
                layer: None,
                thickness: 0.0,
                quantity: q,
                perimeter: 0.0,
                label: Some(format!(
                    "{shown} {} – Rigips {}: {}",
                    if unit == "?" {
                        "(jednotka v dátach Rigips nejasná)"
                    } else {
                        unit
                    },
                    sys.label(),
                    part.2
                )),
            });
        }
    }
    out
}

/// A suspended ceiling's metal substructure (George 2026-12-08): each
/// part of the maker's system its build-up names
/// ([`crate::Assembly::grid`]), as much as the maker's calculator gives
/// per m² of the ceilings on a storey, waste not counted.
pub fn grid_lines(model: &Model) -> Vec<Line> {
    use crate::ceilinggrid::{self, Unit};
    // (level, system, item) → (first ceiling, m²)
    type Key = (ElementId, &'static str, usize);
    let mut sums: Vec<(Key, ElementId, f64)> = vec![];
    for e in model.iter() {
        let ElementKind::Ceiling(c) = &e.kind else {
            continue;
        };
        let Some((_, a)) = crate::assembly::assembly_of(model, e) else {
            continue;
        };
        let Some(sys) = a.grid.as_deref().and_then(ceilinggrid::system) else {
            continue;
        };
        let Some(outline) = c.outline(model) else {
            continue;
        };
        let area = crate::polygon::signed_area2(&outline).abs() / 2.0;
        for k in 0..sys.items.len() {
            let key = (c.level, sys.key, k);
            match sums.iter_mut().find(|s| s.0 == key) {
                Some(s) => s.2 += area,
                None => sums.push((key, e.id, area)),
            }
        }
    }
    sums.into_iter()
        .filter_map(|((level, key, k), element, area)| {
            let sys = ceilinggrid::system(key)?;
            let item = sys.items[k];
            let amount = item.per_m2 * area;
            // the ceiling's area stays on its layers' lines
            let mut q = Quantity::default();
            let shown = match item.unit {
                Unit::Metre => {
                    q.length = amount;
                    format!("{:.1}", amount).replace('.', ",")
                }
                Unit::Piece => {
                    q.count = (amount - 1e-6).ceil().max(0.0) as usize;
                    q.count.to_string()
                }
                Unit::Kilogram => format!("{:.1}", amount).replace('.', ","),
            };
            Some(Line {
                element,
                category: "Ceilings",
                level: Some(level),
                material: None,
                layer: None,
                thickness: 0.0,
                quantity: q,
                perimeter: 0.0,
                label: Some(format!(
                    "{shown} {} – {}: {}",
                    item.unit.label(),
                    sys.name,
                    item.name
                )),
            })
        })
        .collect()
}

/// The bars of the cast elements' reinforcement, as the program works
/// them out from their checks (set as it starts: the design lives
/// outside this crate).
static REBAR_LINES: std::sync::OnceLock<fn(&Model) -> Vec<Line>> = std::sync::OnceLock::new();

/// Give the take-off the reinforcement's lines (category
/// "Reinforcement", beside the KARI meshes).
pub fn set_rebar_lines(f: fn(&Model) -> Vec<Line>) {
    let _ = REBAR_LINES.set(f);
}

/// The welded meshes laid in slabs (George 2026-11-27): a line for each
/// mesh on a storey, its designation, sheets with their laps and weight
/// in tonnes, its area the slabs' area reinforced.
pub fn kari_lines(model: &Model) -> Vec<Line> {
    crate::kari::laid(model)
        .into_iter()
        .map(|l| {
            let t = format!("{:.3}", l.kg() / 1000.0).replace('.', ",");
            let label = crate::words::tr(if l.top {
                "KARI mesh {d}, top edge – {n} pcs, lap {lap} mm, {t} t"
            } else {
                "KARI mesh {d}, bottom edge – {n} pcs, lap {lap} mm, {t} t"
            })
            .replace("{d}", &l.mesh.designation())
            .replace("{n}", &l.pieces.to_string())
            .replace("{lap}", &format!("{:.0}", l.lap * 1000.0))
            .replace("{t}", &t);
            Line {
                element: l.slabs[0],
                category: "Reinforcement",
                level: Some(l.level),
                material: None,
                layer: None,
                thickness: l.mesh.wire / 1000.0,
                quantity: Quantity {
                    area: l.area,
                    count: l.pieces,
                    ..Default::default()
                },
                perimeter: 0.0,
                label: Some(label),
            }
        })
        .collect()
}

/// The quantities of one material, or of one level, added up.
#[derive(Clone, Debug, PartialEq)]
pub struct Total {
    /// The material, or the level; `None` for lines without one.
    pub key: Option<ElementId>,
    pub quantity: Quantity,
    /// How many elements it is in (an element counts once even with two
    /// layers of it).
    pub elements: usize,
    /// The material's rate, and what it comes to.
    pub rate: Option<Rate>,
    pub cost: Option<f64>,
}

fn total_by(
    model: &Model,
    lines: &[Line],
    key: impl Fn(&Line) -> Option<ElementId>,
    priced: bool,
) -> Vec<Total> {
    let mut order: Vec<Option<ElementId>> = Vec::new();
    let mut sums: std::collections::HashMap<Option<ElementId>, (Quantity, Vec<ElementId>)> =
        Default::default();
    for l in lines {
        let k = key(l);
        let entry = sums.entry(k).or_insert_with(|| {
            order.push(k);
            Default::default()
        });
        entry.0.add(&l.quantity);
        if !entry.1.contains(&l.element) {
            entry.1.push(l.element);
        }
    }
    order
        .into_iter()
        .map(|k| {
            let (mut quantity, elements) = sums.remove(&k).unwrap_or_default();
            // a piece is an element, not a layer of one
            quantity.count = elements.len();
            let rate = if priced {
                k.and_then(|m| rate_of(model, m))
            } else {
                None
            };
            let cost = rate.map(|r| r.amount * r.per.of(&quantity));
            Total {
                key: k,
                quantity,
                elements: elements.len(),
                rate,
                cost,
            }
        })
        .collect()
}

/// The rate set on material `id`.
pub fn rate_of(model: &Model, id: ElementId) -> Option<Rate> {
    match &model.get(id)?.kind {
        ElementKind::Material(m) => m.rate,
        _ => None,
    }
}

/// Totals for each material, in the order they first appear, priced by
/// each material's rate.
pub fn by_material(model: &Model, lines: &[Line]) -> Vec<Total> {
    total_by(model, lines, |l| l.material, true)
}

/// Totals for each level, lowest first. Their cost is the sum of the
/// priced lines on that level.
pub fn by_level(model: &Model, lines: &[Line]) -> Vec<Total> {
    let mut totals = total_by(model, lines, |l| l.level, false);
    for t in &mut totals {
        let cost: Vec<f64> = lines
            .iter()
            .filter(|l| l.level == t.key)
            .filter_map(|l| {
                let r = rate_of(model, l.material?)?;
                // pieces are counted per element on each line
                Some(r.amount * r.per.of(&l.quantity))
            })
            .collect();
        t.cost = (!cost.is_empty()).then(|| cost.iter().sum());
    }
    totals.sort_by(|a, b| {
        let z = |t: &Total| {
            t.key
                .and_then(|l| model.level(l))
                .map_or(f64::NEG_INFINITY, |l| l.elevation)
        };
        z(a).total_cmp(&z(b))
    });
    totals
}

/// What the priced materials of the model come to.
pub fn total_cost(model: &Model, lines: &[Line]) -> f64 {
    by_material(model, lines)
        .iter()
        .filter_map(|t| t.cost)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{layered_house, sample_house};
    use crate::{Document, Element, Transaction};

    #[test]
    fn a_schiedel_chimney_is_listed_by_its_metres_and_weight() {
        let mut model = sample_house();
        let level = model
            .iter()
            .find(|e| matches!(e.kind, ElementKind::Level(_)))
            .unwrap()
            .id;
        let c = crate::chimney::Chimney {
            system: crate::chimney::System::Absolut,
            flue: 200,
            ..Default::default()
        };
        let e = Element::new(
            "Chimney",
            ElementKind::Part(crate::parts::Part::chimney(
                level,
                c,
                glam::DVec2::new(1.0, 1.0),
                glam::DVec2::X,
                0.0,
                6.0,
            )),
        );
        let id = e.id;
        model = Model::from_elements(model.iter().cloned().chain([e])).unwrap();
        let all = lines(&model);
        let l = all.iter().find(|l| l.element == id).unwrap();
        assert_eq!(l.category, "Chimneys");
        assert!((l.quantity.length - 6.0).abs() < 1e-9);
        let area = 0.38 * 0.38 - std::f64::consts::PI * 0.1 * 0.1;
        assert!((l.quantity.volume - area * 6.0).abs() < 1e-3);
        assert_eq!(
            l.label.as_deref(),
            Some("Schiedel ABSOLUT 20 – 380 × 380 mm (87,1 kg/m)")
        );
    }

    #[test]
    fn a_plain_wall_measures_its_face_less_openings_and_its_volume() {
        let model = sample_house();
        let all = lines(&model);
        let (e, w) = model
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Wall(w) => Some((e, w)),
                _ => None,
            })
            .unwrap();
        let mine: Vec<&Line> = all.iter().filter(|l| l.element == e.id).collect();
        assert_eq!(mine.len(), 1);
        let q = mine[0].quantity;
        assert!(q.area <= w.length() * w.height + 1e-9);
        assert!((q.volume - q.area * w.thickness).abs() < 1e-9);
        assert!((q.length - w.length()).abs() < 1e-9);
        assert_eq!(q.count, 1);
        assert_eq!(mine[0].category, "Walls");
    }

    #[test]
    fn a_layered_wall_gives_a_line_per_layer_whose_volumes_add_up() {
        let model = layered_house();
        let all = lines(&model);
        let (e, asm) = model
            .iter()
            .find_map(|e| match &e.kind {
                ElementKind::Wall(_) => assembly_of(&model, e).map(|(_, a)| (e, a.clone())),
                _ => None,
            })
            .expect("the layered house has a layered wall");
        let mine: Vec<&Line> = all.iter().filter(|l| l.element == e.id).collect();
        let solid = asm
            .layers
            .iter()
            .filter(|l| !(l.function == LayerFunction::AirGap && l.material.is_none()))
            .count();
        assert_eq!(mine.len(), solid);
        let area = mine[0].quantity.area;
        for l in &mine {
            assert!(
                (l.quantity.area - area).abs() < 1e-9,
                "each layer covers the face"
            );
            assert!((l.quantity.volume - area * l.thickness).abs() < 1e-9);
            assert!(l.layer.is_some());
        }
    }

    #[test]
    fn rates_cost_out_totals_by_material_and_by_level() {
        let mut doc = Document::from_model(sample_house());
        let all = lines(doc.model());
        let walls = all.iter().find(|l| l.category == "Walls").unwrap();
        let brick = walls.material.expect("the sample walls have a material");
        // 45 for each square metre of it
        let mut m: Element = doc.model().get(brick).unwrap().clone();
        if let ElementKind::Material(mat) = &mut m.kind {
            mat.rate = Some(Rate {
                amount: 45.0,
                per: RateUnit::Area,
            });
        }
        doc.commit(Transaction::new("Rate").replace(doc.model().get(brick).unwrap().clone(), m))
            .unwrap();
        let model = doc.model();
        let all = lines(model);
        let totals = by_material(model, &all);
        let t = totals.iter().find(|t| t.key == Some(brick)).unwrap();
        let area: f64 = all
            .iter()
            .filter(|l| l.material == Some(brick))
            .map(|l| l.quantity.area)
            .sum();
        assert!((t.quantity.area - area).abs() < 1e-9);
        assert!((t.cost.unwrap() - 45.0 * area).abs() < 1e-6);
        // unpriced materials cost nothing
        assert!(totals
            .iter()
            .filter(|t| t.key != Some(brick))
            .all(|t| t.cost.is_none()));
        // the levels' costs add up to the whole
        let levels = by_level(model, &all);
        let sum: f64 = levels.iter().filter_map(|t| t.cost).sum();
        assert!((sum - total_cost(model, &all)).abs() < 1e-6);
        assert!(levels.len() >= 2);
    }

    #[test]
    fn a_rate_survives_saving_and_a_material_without_one_saves_as_before() {
        let r = Rate {
            amount: 12.5,
            per: RateUnit::Volume,
        };
        let text = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<Rate>(&text).unwrap(), r);
        let plain = serde_json::to_string(&crate::Material::default()).unwrap();
        assert!(!plain.contains("rate"));
    }

    /// Doors, windows, objects, the stair and the railings are in the
    /// take-off now, each element once (A7-13).
    #[test]
    fn the_starter_house_counts_its_openings_objects_stair_and_railings() {
        let model = crate::starter::starter_house();
        let all = lines(&model);
        let count = |cat: &str| all.iter().filter(|l| l.category == cat).count();
        let kinds = |k: crate::OpeningKind| {
            model
                .iter()
                .filter(|e| matches!(&e.kind, ElementKind::Opening(o) if o.kind == k))
                .count()
        };
        assert_eq!(count("Doors"), kinds(crate::OpeningKind::Door));
        assert_eq!(count("Windows"), kinds(crate::OpeningKind::Window));
        assert!(count("Doors") > 0 && count("Windows") > 0);
        assert_eq!(count("Stairs"), 1);
        assert!(count("Railings") >= 1);
        assert!(count("Objects") >= 100);
        for l in all.iter().filter(|l| l.category == "Stairs") {
            assert!(
                l.quantity.volume > 0.5 && l.quantity.length > 2.0,
                "{:?}",
                l.quantity
            );
        }
        for l in all.iter().filter(|l| l.category == "Railings") {
            assert!(l.quantity.length > 0.5);
        }
    }

    /// Two walls meeting at a corner: their volumes add up to the walls'
    /// footprint, the corner counted once (it was counted twice, or not
    /// at all, by centreline length times thickness).
    #[test]
    fn walls_meeting_at_a_corner_count_it_once() {
        let mut doc = Document::from_model(sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let a = Element::new(
            "A",
            ElementKind::Wall(crate::Wall::new(
                level,
                glam::DVec2::new(50.0, 0.0),
                glam::DVec2::new(54.0, 0.0),
                0.3,
                3.0,
            )),
        );
        let b = Element::new(
            "B",
            ElementKind::Wall(crate::Wall::new(
                level,
                glam::DVec2::new(54.0, 0.0),
                glam::DVec2::new(54.0, 3.0),
                0.3,
                3.0,
            )),
        );
        let (ia, ib) = (a.id, b.id);
        doc.commit(Transaction::new("corner").insert(a).insert(b))
            .unwrap();
        let all = lines(doc.model());
        let vol: f64 = all
            .iter()
            .filter(|l| l.element == ia || l.element == ib)
            .map(|l| l.quantity.volume)
            .sum();
        // the L's footprint: 4.15 x 0.3 along x, plus 3.15 x 0.3 up y, less
        // the 0.3 x 0.3 square both would share
        let footprint = 4.15 * 0.3 + 3.15 * 0.3 - 0.3 * 0.3;
        assert!(
            (vol - footprint * 3.0).abs() < 1e-6,
            "walls {vol:.4} m3, footprint {:.4} m3",
            footprint * 3.0
        );
    }

    /// A wall of a Rigips system lists the parts its m² take, by the
    /// maker's calculator, on its face area (openings out).
    #[test]
    fn a_rigips_wall_lists_its_parts_by_its_area() {
        let mut doc = Document::from_model(sample_house());
        let level = doc.model().levels().next().unwrap().0.id;
        let s = crate::drywall::built_in()
            .iter()
            .find(|s| s.code == "3.40.06 XR")
            .unwrap();
        let (tx, asm) = crate::drywall::add_to_project(doc.model(), s);
        doc.commit(tx).unwrap();
        let mut w = crate::Wall::new(
            level,
            glam::DVec2::new(60.0, 0.0),
            glam::DVec2::new(64.0, 0.0),
            0.15,
            3.0,
        );
        w.assembly = Some(asm);
        let e = Element::new("XR", ElementKind::Wall(w));
        let id = e.id;
        doc.commit(Transaction::new("wall").insert(e)).unwrap();
        let all = lines(doc.model());
        let face: f64 = all
            .iter()
            .filter(|l| l.element == id && l.layer.map(|x| x.0) == Some(0) && l.label.is_none())
            .map(|l| l.quantity.area)
            .sum();
        assert!(face > 11.0 && face < 13.0, "face {face}");
        let parts: Vec<&Line> = all
            .iter()
            .filter(|l| {
                l.element == id
                    && l.label
                        .as_deref()
                        .is_some_and(|t| t.contains("Rigips 3.40.06 XR"))
            })
            .collect();
        assert_eq!(parts.len(), s.parts.len(), "{parts:?}");
        let studs = s
            .parts
            .iter()
            .find(|p| p.0.starts_with("profiles_rcw"))
            .unwrap();
        assert_eq!(studs.3, "bm");
        let l = parts
            .iter()
            .find(|l| l.label.as_deref().unwrap().contains(&studs.2))
            .unwrap();
        assert!((l.quantity.length - studs.1 * face).abs() < 1e-6);
        let screws = s.parts.iter().find(|p| p.3 == "ks").unwrap();
        let l = parts
            .iter()
            .find(|l| l.label.as_deref().unwrap().ends_with(&screws.2))
            .unwrap();
        assert_eq!(l.quantity.count, (screws.1 * face - 1e-6).ceil() as usize);
    }
}
