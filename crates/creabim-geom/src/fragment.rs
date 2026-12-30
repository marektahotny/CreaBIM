//! The heated envelope of the building for an energy assessment, and its
//! export as a project file of ISOVER Fragment "Projektové hodnotenie"
//! (fragment.isover.sk), the web application Slovak designers make the
//! projektové energetické hodnotenie in. The file is the application's
//! own: a dump of its form, each field `{type, value}` under its section
//! (see `docs/fragment-export.md` for every field and where it comes
//! from). Fragment computes the assessment itself; CreaBIM gives it what
//! the model knows: the surfaces of the envelope with their build-ups'
//! U, the windows and doors in them with their Uw, the heated floor areas
//! and volumes, the building's size and use.
//!
//! What is heated: every room but a garage and the open-air ones
//! (loggias, terraces, balconies, porches). The envelope, by Fragment's kinds
//! (STN 73 0540-2's rows, see [`SurfaceKind`]):
//! - the outer walls along heated rooms, one row each wall and storey,
//!   on their outer face from corner to corner and storey high (floor to
//!   floor, the top storey its own height), facing their way; where the
//!   outside ground is above the storey's floor, the part under it is a
//!   wall against the ground by how deep the ground reaches;
//! - the walls between heated and unheated rooms;
//! - under heated rooms with nothing heated under them: the slab they
//!   stand on, by its outline where only heated rooms stand on it (else
//!   the rooms' areas): on the ground on the lowest storey, split into
//!   the strip within 2,0 m of the outer walls' inner face and the rest;
//!   over an unheated room; over the outside;
//! - over heated rooms with nothing heated over them: the slab of the
//!   storey above (under an unheated attic or room), else the roof.
//!
//! The outside ground is the lowest point of the terrain at the building
//! (else ±0,000). The reduction factors bx stay 1: Fragment's own table
//! of them is set there.
//!
//! The location is not set: Fragment keeps its municipalities under
//! codes of its own, and choosing the municipality there fills the
//! climate (temperature region, degree days, monthly temperatures).

use crate::fragmentplace;
use creabim_core::assembly::assembly_of;
use creabim_core::roomtype::RoomType;
use creabim_core::{levels, polygon, room, thermal, ElementId, ElementKind, Model, OpeningKind};
use creabim_services::{heatloss, recuperation};
use glam::DVec2;
use serde_json::{json, Value};

/// What kind of surface a row of Fragment's "Skladba plôch" is: its
/// "Druh" list, the rows of STN 73 0540-2's table of required U.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    /// VSS 1, an outer wall (and a roof steeper than 45°).
    OuterWall,
    /// PSS 2, a flat or pitched roof up to 45°.
    Roof,
    /// SVP 3, a ceiling over the outside (a floor over a passage).
    OverOutside,
    /// SNP 4, a ceiling under an unheated space (an attic).
    UnderUnheated,
    /// VSH 5, an inner wall, heat flowing across (to a garage).
    InnerWall,
    /// VDH 6, an inner ceiling, heat flowing up (an unheated room over).
    InnerUp,
    /// VHD 7, an inner floor, heat flowing down (an unheated room under).
    InnerDown,
    /// SZ1 8, SZ2 9, SZ3 10: a wall against the ground no deeper than
    /// 0,5 m, 0,5 to 2,0 m, deeper.
    GroundWall1,
    GroundWall2,
    GroundWall3,
    /// PV1 11: a floor on the ground at most 0,5 m under the outside
    /// ground and within 2,0 m of the outer walls' inner face.
    FloorEdge,
    /// PVT 12: the rest of a floor on the ground.
    FloorOther,
}

impl SurfaceKind {
    /// Fragment's code, which is also the place in its list.
    pub fn code(self) -> i64 {
        use SurfaceKind::*;
        match self {
            OuterWall => 1,
            Roof => 2,
            OverOutside => 3,
            UnderUnheated => 4,
            InnerWall => 5,
            InnerUp => 6,
            InnerDown => 7,
            GroundWall1 => 8,
            GroundWall2 => 9,
            GroundWall3 => 10,
            FloorEdge => 11,
            FloorOther => 12,
        }
    }

    /// Its abbreviation in Fragment.
    pub fn abbr(self) -> &'static str {
        [
            "VSS", "PSS", "SVP", "SNP", "VSH", "VDH", "VHD", "SZ1", "SZ2", "SZ3", "PV1", "PVT",
        ][(self.code() - 1) as usize]
    }

    pub fn name(self) -> &'static str {
        use SurfaceKind::*;
        match self {
            OuterWall => "obvodová stena",
            Roof => "strecha",
            OverOutside => "strop nad exteriérom",
            UnderUnheated => "strop pod nevykurovaným priestorom",
            InnerWall => "stena k nevykurovanému priestoru",
            InnerUp => "strop k nevykurovanému priestoru",
            InnerDown => "podlaha nad nevykurovaným priestorom",
            GroundWall1 | GroundWall2 | GroundWall3 => "stena k zemine",
            FloorEdge => "podlaha na teréne do 2 m od steny",
            FloorOther => "podlaha na teréne",
        }
    }

    /// A wall to the ground by how deep the ground reaches, m.
    pub fn ground_wall(depth: f64) -> SurfaceKind {
        if depth <= 0.5 {
            SurfaceKind::GroundWall1
        } else if depth <= 2.0 {
            SurfaceKind::GroundWall2
        } else {
            SurfaceKind::GroundWall3
        }
    }

    pub fn horizontal(self) -> bool {
        use SurfaceKind::*;
        !matches!(
            self,
            OuterWall | InnerWall | GroundWall1 | GroundWall2 | GroundWall3
        )
    }

    /// Part of the heat-losing envelope (Fragment's "obal").
    pub fn envelope(self) -> bool {
        true
    }
}

/// What fills an opening: Fragment's "Druh otvoru".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApertureKind {
    /// OK, a window.
    Window,
    /// PD, a glazed door.
    GlazedDoor,
    /// DV, a solid door.
    Door,
}

impl ApertureKind {
    /// Fragment's code: OK 1, SO 2, PD 3, DV 4, PR 5, PS 6, in the order
    /// of its list (the sample holds OK as 1 and PD as 3).
    pub fn code(self) -> i64 {
        match self {
            ApertureKind::Window => 1,
            ApertureKind::GlazedDoor => 3,
            ApertureKind::Door => 4,
        }
    }
}

/// A window or a door in a surface.
#[derive(Clone, Debug, PartialEq)]
pub struct Aperture {
    pub kind: ApertureKind,
    pub name: String,
    pub width: f64,
    pub height: f64,
    /// Where its lower left corner is on the surface seen from outside,
    /// m from the surface's left end and its bottom.
    pub x: f64,
    pub y: f64,
    /// Uw from its maker's data sheet; none where it has none.
    pub uw: Option<f64>,
    /// What share of it is glass, %, from its frame, bars and sashes as
    /// modelled (Fragment's "Sklo %", for the solar gains).
    pub glass: f64,
}

impl Aperture {
    pub fn area(&self) -> f64 {
        self.width * self.height
    }
}

/// One surface of the envelope.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub kind: SurfaceKind,
    pub name: String,
    /// The storey it belongs to.
    pub storey: String,
    /// Length and height (a wall), or the two sides of the rectangle of
    /// the same area (a floor, a ceiling, a roof), m.
    pub length: f64,
    pub width: f64,
    /// Its area with the openings, m².
    pub gross: f64,
    /// Where it faces, degrees clockwise from north; none for the
    /// horizontal ones.
    pub azimuth: Option<f64>,
    /// U of its build-up, W/(m²K); none where a layer lacks λ.
    pub u: Option<f64>,
    /// R of its layers, m²K/W.
    pub r: Option<f64>,
    /// Its thickness, mm.
    pub thickness: f64,
    /// The build-up's name and its layers in words.
    pub assembly: String,
    pub layers: String,
    pub openings: Vec<Aperture>,
    /// Where it stands in the building, for Fragment's 3D builder
    /// ("Stavitel"); none where it is not known.
    pub place: Option<Place>,
    /// Its true outline in plan (a floor, a ceiling, a flat roof), at most
    /// [`STAVITEL_POINTS`] corners: Fragment's builder draws it as a
    /// "voľný polygón" instead of the rectangle of the same area.
    pub shape: Option<Vec<DVec2>>,
    /// A floor, a ceiling or a roof: the plan outlines it covers, and
    /// whether they are its true extent (flat, not split by area into
    /// PV1/PVT), so that the builder may draw them.
    pub regions: Vec<Vec<DVec2>>,
    pub drawable: bool,
}

/// Corners of Fragment's "voľný polygón" (points A…L).
pub const STAVITEL_POINTS: usize = 12;

/// The outline without repeated corners and corners on a straight run.
fn clean_outline(poly: &[DVec2]) -> Vec<DVec2> {
    let mut pts: Vec<DVec2> = vec![];
    for p in poly {
        if pts.last().is_none_or(|q| q.distance(*p) > 1e-4) {
            pts.push(*p);
        }
    }
    while pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) <= 1e-4 {
        pts.pop();
    }
    loop {
        let n = pts.len();
        if n < 4 {
            return pts;
        }
        let straight = (0..n).find(|&i| {
            let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let (u, v) = (b - a, c - b);
            u.perp_dot(v).abs() <= 1e-6 * (u.length() * v.length()).max(1e-9) && u.dot(v) > 0.0
        });
        match straight {
            Some(i) => {
                pts.remove(i);
            }
            None => return pts,
        }
    }
}

/// `poly` cut into pieces of at most [`STAVITEL_POINTS`] corners, by
/// straight cuts across its longer side through one of its own corners;
/// none where it cannot be.
fn stavitel_pieces(poly: &[DVec2], depth: u32) -> Option<Vec<Vec<DVec2>>> {
    let poly = clean_outline(poly);
    if poly.len() < 3 {
        return Some(vec![]);
    }
    if poly.len() <= STAVITEL_POINTS {
        return Some(vec![poly]);
    }
    if depth == 0 {
        return None;
    }
    let (lo, hi) = poly.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let along_x = hi.x - lo.x >= hi.y - lo.y;
    let axis = |p: &DVec2| if along_x { p.x } else { p.y };
    let mid = (axis(&lo) + axis(&hi)) / 2.0;
    // the corner nearest the middle, not on the edge of the box
    let cut = poly
        .iter()
        .map(axis)
        .filter(|c| *c > axis(&lo) + 0.05 && *c < axis(&hi) - 0.05)
        .min_by(|a, b| (a - mid).abs().total_cmp(&(b - mid).abs()))?;
    let big = 1e6;
    let (a_hi, b_lo) = if along_x {
        (DVec2::new(cut, big), DVec2::new(cut, -big))
    } else {
        (DVec2::new(big, cut), DVec2::new(-big, cut))
    };
    let area = |p: &[DVec2]| polygon::signed_area2(p).abs() / 2.0;
    let whole = area(&poly);
    let mut out = vec![];
    for half in [
        crate::thermalcut::clip_box(&poly, DVec2::splat(-big), a_hi),
        crate::thermalcut::clip_box(&poly, b_lo, DVec2::splat(big)),
    ] {
        out.extend(stavitel_pieces(&half, depth - 1)?);
    }
    let sum: f64 = out.iter().map(|p| area(p)).sum();
    // a half that fell apart into parts joined by seams on the cut
    ((sum - whole).abs() <= 1e-6 * whole.max(1.0)).then_some(out)
}

/// Where a surface stands: a wall from its left end seen from outside
/// (`origin`, on its outer face) along `angle` up from `base`; a floor,
/// ceiling or roof as its rectangle ([`Surface::length`] along `angle`,
/// [`Surface::width`] to its left seen from above… i.e. towards −perp)
/// from the corner `origin` at height `base`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Plan point, m.
    pub origin: DVec2,
    /// Plan direction of its length, radians from +X counter-clockwise.
    pub angle: f64,
    /// Height of its bottom (a wall) or of itself (a floor), m from ±0.
    pub base: f64,
    pub horizontal: bool,
}

impl Surface {
    /// Its area less its openings', m².
    pub fn net(&self) -> f64 {
        (self.gross - self.openings.iter().map(Aperture::area).sum::<f64>()).max(0.0)
    }
}

/// A heated storey: its rooms' floor area and volume.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatedStorey {
    pub name: String,
    pub area: f64,
    pub height: f64,
    pub volume: f64,
}

/// The envelope and what Fragment asks of the building.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Envelope {
    pub surfaces: Vec<Surface>,
    pub storeys: Vec<HeatedStorey>,
    /// The building's size west–east, south–north and its height, m.
    pub size: [f64; 3],
    /// What the export could not tell, in Slovak, for the designer.
    pub warnings: Vec<String>,
}

/// A room heated in winter: not a garage and not in the open air.
pub(crate) fn heated(name: &str, r: &creabim_core::Room) -> bool {
    let porch = ["porch", "zápraž", "zapraz"]
        .iter()
        .any(|w| name.to_lowercase().contains(w) || r.occupancy.to_lowercase().contains(w));
    RoomType::of(&r.occupancy, name) != RoomType::Garage && !room::is_open_air(name, r) && !porch
}

struct RoomAt {
    id: ElementId,
    level: ElementId,
    elevation: f64,
    outline: Vec<DVec2>,
    at: DVec2,
    area: f64,
    height: f64,
    heated: bool,
}

/// The heated envelope of the model.
pub fn envelope(model: &Model) -> Envelope {
    let mut out = Envelope::default();
    let storeys = levels::sorted(model);
    let all: Vec<RoomAt> = model
        .iter()
        .filter_map(|e| {
            let ElementKind::Room(r) = &e.kind else {
                return None;
            };
            let s = room::shape(model, e.id).filter(|s| s.outline.len() > 2)?;
            Some(RoomAt {
                id: e.id,
                level: r.level,
                elevation: model.level(r.level).map_or(0.0, |l| l.elevation),
                area: room::net_area(model, r, &s),
                height: room::height(model, r),
                at: r.at,
                outline: s.outline,
                heated: heated(&e.name, r),
            })
        })
        .collect();
    if !all.iter().any(|r| r.heated) {
        out.warnings
            .push("V modeli nie sú vykurované miestnosti: obálka je prázdna.".into());
        return out;
    }
    let north = model.project_info().map_or(0.0, |(_, p)| p.true_north);
    // the outside ground at the building: its lowest point, else ±0.000
    let ground = crate::summary::ground_at_building(model).map_or(0.0, |g| g.0);
    let room_at = |level: ElementId, p: DVec2| {
        all.iter()
            .find(|r| r.level == level && polygon::contains(&r.outline, p))
    };
    let mut corners: Vec<DVec2> = vec![];
    let mut top = f64::MIN;
    let mut bottom = f64::MAX;
    for (k, (level, lname, l)) in storeys.iter().enumerate() {
        let here: Vec<&RoomAt> = all
            .iter()
            .filter(|r| r.level == *level && r.heated)
            .collect();
        if here.is_empty() {
            continue;
        }
        let storey_h = storeys
            .get(k + 1)
            .map(|n| n.2.elevation - l.elevation)
            .filter(|h| *h > 0.1)
            .unwrap_or(l.height);
        bottom = bottom.min(l.elevation);
        top = top.max(l.elevation + storey_h);
        let area: f64 = here.iter().map(|r| r.area).sum();
        let volume: f64 = here.iter().map(|r| r.area * r.height).sum();
        out.storeys.push(HeatedStorey {
            name: lname.clone(),
            area,
            height: if area > 0.0 { volume / area } else { 0.0 },
            volume,
        });
        // the outer walls along heated rooms, on their outer face; the
        // ground against the part of them under it
        let faces = outer_faces(model, *level, &|p| room_at(*level, p).map(|r| r.heated));
        let soil = (ground - l.elevation).min(storey_h);
        for f in &faces {
            corners.extend([f.a, f.b]);
            let e = model.get(f.wall).expect("a wall of the model");
            let mut s = surface(model, e, SurfaceKind::OuterWall, lname);
            s.length = round3(f.a.distance(f.b));
            s.azimuth = Some(heatloss::azimuth(f.out, north));
            s.openings = apertures(model, f.wall, f.a, f.b);
            let along = f.b - f.a;
            s.place = Some(Place {
                origin: f.a,
                angle: along.y.atan2(along.x),
                base: l.elevation,
                horizontal: false,
            });
            if soil > 0.05 {
                let mut g = s.clone();
                g.kind = SurfaceKind::ground_wall(soil);
                g.width = round3(soil);
                g.gross = g.length * soil;
                g.openings.clear();
                out.surfaces.push(g);
                s.width = round3(storey_h - soil);
                if let Some(p) = &mut s.place {
                    p.base += soil;
                }
                for o in &mut s.openings {
                    o.y = (o.y - soil).max(0.0);
                }
            } else {
                s.width = round3(storey_h);
            }
            s.width = round3(s.width * creabim_core::freeform::factors(model, e).0);
            s.gross = s.length * s.width;
            if s.width > 0.05 {
                out.surfaces.push(s);
            }
        }
        // the walls between heated and unheated rooms (a garage)
        let outer: Vec<ElementId> = faces.iter().map(|f| f.wall).collect();
        for e in model.iter() {
            let ElementKind::Wall(w) = &e.kind else {
                continue;
            };
            if w.level != *level || outer.contains(&e.id) || w.is_arc() {
                continue;
            }
            let d = (w.end - w.start).normalize_or_zero();
            let mid = (w.start + w.end) / 2.0;
            let side = |s: f64| room_at(*level, mid + d.perp() * s * (w.thickness / 2.0 + 0.1));
            let toward = match (side(1.0), side(-1.0)) {
                (Some(a), Some(b)) if a.heated && !b.heated => -d.perp(),
                (Some(a), Some(b)) if !a.heated && b.heated => d.perp(),
                _ => continue,
            };
            let mut s = surface(model, e, SurfaceKind::InnerWall, lname);
            s.length = round3(w.start.distance(w.end));
            s.width = round3(storey_h);
            s.width = round3(s.width * creabim_core::freeform::factors(model, e).0);
            s.gross = s.length * s.width;
            s.azimuth = Some(heatloss::azimuth(toward, north));
            s.openings = apertures(model, e.id, w.start, w.end);
            s.place = Some(Place {
                origin: w.start,
                angle: d.y.atan2(d.x),
                base: l.elevation,
                horizontal: false,
            });
            out.surfaces.push(s);
        }
    }
    // the floors under and the ceilings or roofs over heated rooms
    let elevation = |id: ElementId| model.level(id).map_or(0.0, |l| l.elevation);
    let lowest = storeys
        .iter()
        .filter(|s| all.iter().any(|r| r.level == s.0))
        .map(|s| s.2.elevation)
        .fold(f64::MAX, f64::min);
    let slab_at = |level: ElementId, p: DVec2| {
        model.iter().find(|e| {
            matches!(&e.kind, ElementKind::Slab(s)
                if s.level == level && s.boundary.len() > 2 && polygon::contains(&s.boundary, p))
        })
    };
    let mut groups: Vec<(ElementId, SurfaceKind, Vec<usize>)> = vec![];
    let mut push = |id: ElementId, kind: SurfaceKind, i: usize| match groups
        .iter_mut()
        .find(|g| g.0 == id && g.1 == kind)
    {
        Some(g) => g.2.push(i),
        None => groups.push((id, kind, vec![i])),
    };
    let mut nothing_over = 0;
    let mut nothing_under = 0;
    for (i, r) in all.iter().enumerate() {
        if !r.heated {
            continue;
        }
        // the nearest room under it and over it
        let under = all
            .iter()
            .filter(|x| x.elevation < r.elevation - 1e-6 && polygon::contains(&x.outline, r.at))
            .max_by(|a, b| a.elevation.total_cmp(&b.elevation));
        let over = all
            .iter()
            .filter(|x| x.elevation > r.elevation + 1e-6 && polygon::contains(&x.outline, r.at))
            .min_by(|a, b| a.elevation.total_cmp(&b.elevation));
        let below_kind = match under {
            Some(x) if x.heated => None,
            Some(_) => Some(SurfaceKind::InnerDown),
            None if r.elevation <= lowest + 1e-6 => Some(SurfaceKind::FloorOther),
            None => Some(SurfaceKind::OverOutside),
        };
        if let Some(kind) = below_kind {
            match slab_at(r.level, r.at) {
                Some(s) => push(s.id, kind, i),
                None => nothing_under += 1,
            }
        }
        if over.is_some_and(|x| x.heated) {
            continue;
        }
        // the slab of the next storey up, else a roof
        let next = storeys
            .iter()
            .map(|s| s.0)
            .filter(|id| elevation(*id) > r.elevation + 1e-6)
            .min_by(|a, b| elevation(*a).total_cmp(&elevation(*b)));
        let ceiling = next.and_then(|n| slab_at(n, r.at));
        let kind = if over.is_some() {
            SurfaceKind::InnerUp
        } else {
            SurfaceKind::UnderUnheated
        };
        // a ceiling with a build-up (podhľad) under the attic first
        // (George 2026-11-23)
        let hung = room::built_ceiling_over(model, r.id, r.level, r.at);
        match (hung, ceiling) {
            (Some(c), _) if over.is_none() => push(c.id, SurfaceKind::UnderUnheated, i),
            (_, Some(c)) => push(c.id, kind, i),
            (Some(c), None) => push(c.id, kind, i),
            (None, None) => {
                let roof = model.iter().find(|e| {
                    matches!(&e.kind, ElementKind::Roof(rf)
                        if rf.boundary.len() > 2 && polygon::contains(&rf.boundary, r.at))
                });
                match roof {
                    Some(e) => push(e.id, SurfaceKind::Roof, i),
                    None => nothing_over += 1,
                }
            }
        }
    }
    if nothing_over > 0 {
        out.warnings.push(format!(
            "Nad {nothing_over} vykurovanými miestnosťami nie je strop ani strecha: chýbajú v obálke."
        ));
    }
    if nothing_under > 0 {
        out.warnings.push(format!(
            "Pod {nothing_under} vykurovanými miestnosťami nie je doska: chýbajú v obálke."
        ));
    }
    for (id, kind, of) in &groups {
        let e = model.get(*id).expect("an element of the model");
        let level = all[of[0]].level;
        let storey = model.get(level).map_or(String::new(), |l| l.name.clone());
        // the element's outline where only these rooms are on it, else
        // the rooms' own outlines
        let (outline, holes): (Vec<DVec2>, Vec<Vec<DVec2>>) = match &e.kind {
            ElementKind::Slab(s) => (s.outline(), s.holes.clone()),
            ElementKind::Roof(r) => (r.boundary.clone(), vec![]),
            ElementKind::Ceiling(c) => (c.outline(model).unwrap_or_default(), vec![]),
            _ => continue,
        };
        let own: Vec<Vec<DVec2>> = of.iter().map(|i| all[*i].outline.clone()).collect();
        let others = covered(model, level, &outline, &own) < 0.95;
        let regions: Vec<Vec<DVec2>> = if others || matches!(e.kind, ElementKind::Roof(_)) {
            of.iter().map(|i| all[*i].outline.clone()).collect()
        } else {
            vec![outline.clone()]
        };
        let plan: f64 = if others || matches!(e.kind, ElementKind::Roof(_)) {
            of.iter().map(|i| all[*i].area).sum()
        } else {
            let h: f64 = holes
                .iter()
                .map(|h| polygon::signed_area2(h).abs() / 2.0)
                .sum();
            (polygon::signed_area2(&outline).abs() / 2.0 - h).max(0.0)
        };
        let mut kind = *kind;
        let mut slope = 1.0;
        if let ElementKind::Roof(rf) = &e.kind {
            let pitch = if matches!(rf.shape, creabim_core::RoofShape::Flat) {
                0.0
            } else {
                rf.pitch.clamp(0.0, 80.0)
            };
            slope = 1.0 / pitch.to_radians().cos();
            if pitch > 45.0 {
                kind = SurfaceKind::OuterWall;
            }
        }
        // where it is: on the rooms' floor, or over them (the next
        // storey's slab, else the rooms' height); its rectangle along the
        // longer side of the outline, as `rectangle` makes it
        let rooms_at = all[of[0]].elevation;
        let under = matches!(
            kind,
            SurfaceKind::FloorOther
                | SurfaceKind::FloorEdge
                | SurfaceKind::InnerDown
                | SurfaceKind::OverOutside
        );
        let at = match &e.kind {
            _ if under => rooms_at,
            ElementKind::Slab(sl) => elevation(sl.level),
            _ => rooms_at + of.iter().map(|i| all[*i].height).fold(0.0_f64, f64::max),
        };
        let parts: Vec<(SurfaceKind, f64)> = if kind == SurfaceKind::FloorOther {
            // within 2 m of the outer walls' inner face, and no deeper
            // than 0,5 m under the outside ground: PV1; the rest PVT
            let depth = ground - elevation(level);
            let edge = if depth > 0.5 {
                0.0
            } else {
                near_walls(model, level, &regions, 2.0)
            };
            vec![
                (SurfaceKind::FloorEdge, plan * edge),
                (SurfaceKind::FloorOther, plan * (1.0 - edge)),
            ]
        } else {
            vec![(kind, plan * slope)]
        };
        // a single part, flat and as big as what it covers: its true
        // outline, drawn in Fragment's builder (George 2026-12-08: the
        // ceiling looked unfinished as rectangles); the drawing and the
        // place come after floors/ceilings of one storey are merged
        let drawn: Option<Vec<Vec<DVec2>>> = (parts.len() == 1 && (slope - 1.0).abs() < 1e-9)
            .then(|| {
                if others || matches!(e.kind, ElementKind::Roof(_)) {
                    Some(regions.clone())
                } else if holes.is_empty() {
                    Some(vec![outline.clone()])
                } else {
                    None
                }
            })
            .flatten();
        // a free form's own area, given as a rectangle
        let share = creabim_core::freeform::factors(model, e).0;
        for (kind, area) in parts {
            let area = area * share;
            if area < 0.01 || outline.len() < 3 && drawn.is_none() || e.free.is_some() {
                if area >= 0.01 {
                    let mut s = surface(model, e, kind, &storey);
                    (s.length, s.width) = rectangle(&outline, area);
                    s.gross = area;
                    out.surfaces.push(s);
                }
                continue;
            }
            let mut s = surface(model, e, kind, &storey);
            s.gross = area;
            s.drawable = drawn.is_some();
            s.regions = drawn.clone().unwrap_or_else(|| vec![outline.clone()]);
            s.place = Some(Place {
                origin: DVec2::ZERO,
                angle: 0.0,
                base: at,
                horizontal: true,
            });
            out.surfaces.push(s);
        }
    }
    // how big the building is, along true north
    let t = north.to_radians();
    let (n, east) = (DVec2::new(-t.sin(), t.cos()), DVec2::new(t.cos(), t.sin()));
    let span = |axis: DVec2| {
        let (lo, hi) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| {
            (lo.min(p.dot(axis)), hi.max(p.dot(axis)))
        });
        (hi - lo).max(0.0)
    };
    let height = crate::summary::figures(model).height.max(top) - bottom.min(top);
    out.size = [round3(span(east)), round3(span(n)), round3(height.max(0.0))];
    for s in &out.surfaces {
        if s.u.is_none() {
            out.warnings.push(format!(
                "{} „{}“ ({}): skladbe chýba λ niektorej vrstvy, U nie je známe.",
                s.kind.abbr(),
                s.name,
                s.storey
            ));
        }
        for o in &s.openings {
            if o.uw.is_none() {
                out.warnings.push(format!(
                    "„{}“ v stene „{}“: chýba Uw (vlastnosti okna/dverí).",
                    o.name, s.name
                ));
            }
        }
    }
    if out.surfaces.iter().any(|s| {
        !matches!(
            s.kind,
            SurfaceKind::OuterWall | SurfaceKind::Roof | SurfaceKind::OverOutside
        )
    }) {
        out.warnings.push(
            "Plochy k zemine a k nevykurovaným priestorom majú bx = 1: nastav ich vo Fragmente (redukčné faktory bx).".into(),
        );
    }
    merge_horizontal(&mut out);
    draw_horizontal(&mut out);
    out
}

/// What a merged floor, ceiling or roof is called.
fn horizontal_name(kind: SurfaceKind) -> &'static str {
    use SurfaceKind::*;
    match kind {
        Roof => "Strecha",
        UnderUnheated | InnerUp => "Strop",
        _ => "Podlaha",
    }
}

/// Floors (ceilings, flat roofs) of one storey of the same kind at the
/// same height become one surface (George 2026-12-08: floors are drawn
/// apart for their finishes, ceilings for their boards, yet Fragment
/// wants the floor and the ceiling): its U is the area-weighted mean, so
/// Σ U·A stays exactly what the parts give; R and the thickness follow.
fn merge_horizontal(out: &mut Envelope) {
    let key = |s: &Surface| {
        s.place
            .filter(|p| p.horizontal && s.kind.horizontal())
            .map(|p| {
                (
                    s.storey.clone(),
                    s.kind.code(),
                    (p.base * 1000.0).round() as i64,
                )
            })
    };
    let mut done: Vec<bool> = vec![false; out.surfaces.len()];
    let mut merged: Vec<Surface> = vec![];
    for i in 0..out.surfaces.len() {
        if done[i] {
            continue;
        }
        done[i] = true;
        let Some(k) = key(&out.surfaces[i]) else {
            merged.push(out.surfaces[i].clone());
            continue;
        };
        let mut group = vec![i];
        for (j, other) in out.surfaces.iter().enumerate().skip(i + 1) {
            if !done[j] && key(other).as_ref() == Some(&k) {
                done[j] = true;
                group.push(j);
            }
        }
        if group.len() == 1 {
            merged.push(out.surfaces[i].clone());
            continue;
        }
        let parts: Vec<&Surface> = group.iter().map(|j| &out.surfaces[*j]).collect();
        let area: f64 = parts.iter().map(|s| s.gross).sum();
        let big = parts
            .iter()
            .max_by(|a, b| a.gross.total_cmp(&b.gross))
            .expect("a part");
        let mut s = (*big).clone();
        s.gross = area;
        s.name = format!("{} {}", horizontal_name(s.kind), s.storey);
        s.u = parts
            .iter()
            .map(|p| p.u.map(|u| u * p.gross))
            .sum::<Option<f64>>()
            .filter(|_| area > 0.0)
            .map(|ua| ua / area);
        // the surface resistances of the largest part: same kind, same flow
        s.r = match (s.u, big.u, big.r) {
            (Some(u), Some(bu), Some(br)) if u > 0.0 && bu > 0.0 => Some(1.0 / u - (1.0 / bu - br)),
            _ => None,
        };
        s.thickness = parts.iter().map(|p| p.thickness * p.gross).sum::<f64>() / area.max(1e-9);
        // each build-up once, with its area and U
        let mut names: Vec<(String, f64, Option<f64>)> = vec![];
        for p in &parts {
            match names.iter_mut().find(|n| n.0 == p.assembly) {
                Some(n) => n.1 += p.gross,
                None => names.push((p.assembly.clone(), p.gross, p.u)),
            }
        }
        let fmt_c = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
        let list: Vec<String> = names
            .iter()
            .map(|(n, a, u)| {
                let n = if n.is_empty() {
                    "bez skladby"
                } else {
                    n.as_str()
                };
                match u {
                    Some(u) => format!("{n} {} m² U {}", fmt_c(*a, 2), fmt_c(*u, 3)),
                    None => format!("{n} {} m²", fmt_c(*a, 2)),
                }
            })
            .collect();
        s.assembly = if names.len() == 1 {
            names[0].0.clone()
        } else {
            format!("Vážený priemer: {}", list.join("; "))
        };
        s.layers = if names.len() == 1 {
            big.layers.clone()
        } else {
            String::new()
        };
        s.regions = parts.iter().flat_map(|p| p.regions.clone()).collect();
        s.drawable = parts.iter().all(|p| p.drawable);
        out.warnings.push(format!(
            "{} ({}): {} častí zlúčených do jednej plochy {} m², U = {} W/(m²K) vážené plochou ({}).",
            s.name,
            s.kind.abbr(),
            parts.len(),
            fmt_c(area, 2),
            s.u.map_or("?".into(), |u| fmt_c(u, 3)),
            list.join("; ")
        ));
        merged.push(s);
    }
    out.surfaces = merged;
}

/// The plan outline of tiles that meet edge to edge (slabs or ceilings
/// drawn room by room): the edges two tiles share cancel, what is left
/// must close into one loop of the same area; none otherwise.
fn union_outline(regions: &[Vec<DVec2>]) -> Option<Vec<DVec2>> {
    const TOL: f64 = 0.005;
    let area = |p: &[DVec2]| polygon::signed_area2(p).abs() / 2.0;
    let regions: Vec<Vec<DVec2>> = regions
        .iter()
        .map(|r| clean_outline(r))
        .filter(|r| r.len() >= 3)
        .collect();
    match regions.len() {
        0 => return None,
        1 => return Some(regions[0].clone()),
        _ => {}
    }
    let mut pts: Vec<DVec2> = vec![];
    let mut id = |p: DVec2| match pts.iter().position(|q| q.distance(p) <= TOL) {
        Some(i) => i,
        None => {
            pts.push(p);
            pts.len() - 1
        }
    };
    let mut loops: Vec<Vec<usize>> = vec![];
    for r in &regions {
        let mut ids: Vec<usize> = r.iter().map(|p| id(*p)).collect();
        if polygon::signed_area2(r) < 0.0 {
            ids.reverse();
        }
        ids.dedup();
        while ids.len() > 1 && ids[0] == ids[ids.len() - 1] {
            ids.pop();
        }
        if ids.len() >= 3 {
            loops.push(ids);
        }
    }
    // every edge split where another tile's corner lies on it
    let mut edges: Vec<(usize, usize)> = vec![];
    for l in &loops {
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            let (pa, pb) = (pts[a], pts[b]);
            let d = pb - pa;
            let len2 = d.length_squared();
            let mut on: Vec<(f64, usize)> = (0..pts.len())
                .filter(|v| *v != a && *v != b)
                .filter_map(|v| {
                    let t = (pts[v] - pa).dot(d) / len2.max(1e-12);
                    let foot = pa + d * t;
                    (t > 0.0 && t < 1.0 && foot.distance(pts[v]) <= TOL).then_some((t, v))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut prev = a;
            for (_, v) in on {
                edges.push((prev, v));
                prev = v;
            }
            edges.push((prev, b));
        }
    }
    // shared edges run both ways: they cancel
    let mut left: Vec<(usize, usize)> = vec![];
    for e in edges {
        if let Some(k) = left.iter().position(|f| *f == (e.1, e.0)) {
            left.swap_remove(k);
        } else if left.contains(&e) {
            return None; // tiles overlap
        } else {
            left.push(e);
        }
    }
    let first = *left.first()?;
    let mut ring = vec![first.0];
    let mut at = first.1;
    let mut used = 1;
    while at != first.0 {
        let mut next = left.iter().filter(|e| e.0 == at);
        let e = next.next()?;
        if next.next().is_some() {
            return None; // tiles touching at a corner only
        }
        ring.push(at);
        at = e.1;
        used += 1;
        if used > left.len() {
            return None;
        }
    }
    if used != left.len() {
        return None; // a hole or a second island
    }
    let ring = clean_outline(&ring.iter().map(|i| pts[*i]).collect::<Vec<_>>());
    let sum: f64 = regions.iter().map(|r| area(r)).sum();
    ((area(&ring) - sum).abs() <= 0.005 * sum.max(1.0)).then_some(ring)
}

/// Where each floor, ceiling and roof goes in Fragment's builder: its
/// true outline as "voľný polygón" (cut into pieces of at most 12
/// corners) where it is drawable, else the rectangle of its area at its
/// outline's corner, PV1 and PVT of one floor side by side.
fn draw_horizontal(out: &mut Envelope) {
    let area = |p: &[DVec2]| polygon::signed_area2(p).abs() / 2.0;
    let mut beside: Vec<((String, i64, i64), f64)> = vec![];
    let mut drawn: Vec<Surface> = vec![];
    for s in std::mem::take(&mut out.surfaces) {
        let Some(base) = s.place.filter(|p| p.horizontal).map(|p| p.base) else {
            drawn.push(s);
            continue;
        };
        if s.regions.is_empty() {
            drawn.push(s);
            continue;
        }
        if s.drawable {
            // one outline if the tiles make one, else each tile itself
            let pieces = union_outline(&s.regions)
                .map(|u| vec![u])
                .unwrap_or_else(|| s.regions.clone())
                .iter()
                .map(|r| stavitel_pieces(r, 3))
                .collect::<Option<Vec<_>>>()
                .map(|v| v.into_iter().flatten().collect::<Vec<_>>())
                .filter(|v| !v.is_empty())
                .filter(|v| {
                    let sum: f64 = v.iter().map(|p| area(p)).sum();
                    (sum - s.gross).abs() <= 0.005 * s.gross.max(1.0)
                });
            if let Some(pieces) = pieces {
                let n = pieces.len();
                for (j, piece) in pieces.into_iter().enumerate() {
                    let mut t = s.clone();
                    if n > 1 {
                        t.name = format!("{} {}/{n}", s.name, j + 1);
                    }
                    t.gross = area(&piece);
                    (t.length, t.width) = rectangle(&piece, t.gross);
                    let (lo, hi) = bounds(&piece);
                    t.place = Some(Place {
                        origin: DVec2::new(lo.x, hi.y),
                        angle: 0.0,
                        base,
                        horizontal: true,
                    });
                    t.shape = Some(piece);
                    t.regions = vec![];
                    drawn.push(t);
                }
                continue;
            }
        }
        // the rectangle of its area along the longer side of what it covers
        let all: Vec<DVec2> = s.regions.iter().flatten().copied().collect();
        let (lo, hi) = bounds(&all);
        let mut t = s;
        (t.length, t.width) = rectangle(&all, t.gross);
        let (origin, angle) = if hi.x - lo.x + 1e-6 >= hi.y - lo.y {
            (DVec2::new(lo.x, hi.y), 0.0)
        } else {
            (lo, std::f64::consts::FRAC_PI_2)
        };
        let k = (
            t.storey.clone(),
            (base * 1000.0).round() as i64,
            ((lo.x + hi.y) * 1000.0).round() as i64,
        );
        let off = match beside.iter_mut().find(|b| b.0 == k) {
            Some(b) => {
                let o = b.1;
                b.1 += t.width;
                o
            }
            None => {
                beside.push((k, t.width));
                0.0
            }
        };
        let e1 = DVec2::new(angle.cos(), angle.sin());
        t.place = Some(Place {
            origin: origin - e1.perp() * off,
            angle,
            base,
            horizontal: true,
        });
        t.regions = vec![];
        drawn.push(t);
    }
    out.surfaces = drawn;
}

fn bounds(pts: &[DVec2]) -> (DVec2, DVec2) {
    pts.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    )
}

/// A surface of element `e` with its build-up's U and layers; its size
/// and openings are the caller's.
fn surface(model: &Model, e: &creabim_core::Element, kind: SurfaceKind, storey: &str) -> Surface {
    let th = thermal::of_element(model, e);
    let (assembly, layers, thickness) = build_up(model, e, th.as_ref());
    Surface {
        kind,
        name: e.name.clone(),
        storey: storey.to_string(),
        length: 0.0,
        width: 0.0,
        gross: 0.0,
        azimuth: None,
        u: th.as_ref().and_then(|t| t.u),
        r: th.as_ref().map(|t| t.r),
        thickness,
        assembly,
        layers,
        openings: vec![],
        place: None,
        shape: None,
        regions: vec![],
        drawable: false,
    }
}

/// The windows and doors in wall `wall`, placed along its face `a` → `b`
/// (left to right seen from outside).
fn apertures(model: &Model, wall: ElementId, a: DVec2, b: DVec2) -> Vec<Aperture> {
    let Some(we) = model.get(wall) else {
        return vec![];
    };
    let ElementKind::Wall(w) = &we.kind else {
        return vec![];
    };
    let asm = assembly_of(model, we).map(|(_, a)| a);
    let length = a.distance(b);
    let d = (w.end - w.start).normalize_or_zero();
    let along = |p: DVec2| (p - a).dot((b - a).normalize_or_zero());
    let mut out = vec![];
    for o in model.iter() {
        let ElementKind::Opening(op) = &o.kind else {
            continue;
        };
        if op.host != wall || !op.is_joinery() {
            continue;
        }
        let p0 = w.start + d * op.offset;
        let p1 = p0 + d * op.width;
        // only those in this face's stretch of the wall
        let mid = along((p0 + p1) / 2.0);
        if mid < 0.0 || mid > length {
            continue;
        }
        let perf = op.performance.as_ref();
        let kind = match op.kind {
            OpeningKind::Window => ApertureKind::Window,
            // a door that lets the sun in is glazed
            _ if perf.is_some_and(|p| p.g.is_some()) => ApertureKind::GlazedDoor,
            _ => ApertureKind::Door,
        };
        out.push(Aperture {
            kind,
            name: o.name.clone(),
            width: op.width,
            height: op.even_height(),
            x: along(p0).min(along(p1)).clamp(0.0, length),
            y: op.sill.max(0.0),
            uw: perf.and_then(|p| p.uw),
            glass: glass_share(op, w, asm),
        });
    }
    out
}

/// The share of opening `o` that is glass, %, as its parts are drawn.
fn glass_share(
    o: &creabim_core::Opening,
    w: &creabim_core::Wall,
    asm: Option<&creabim_core::assembly::Assembly>,
) -> f64 {
    let a = o.area();
    if a <= 0.0 {
        return 0.0;
    }
    let glass = crate::opening::glass_area(o, w, asm);
    (100.0 * glass / a).clamp(0.0, 100.0).round()
}

/// What share of `outline`, outside the walls of `level`, `rooms` cover.
fn covered(model: &Model, level: ElementId, outline: &[DVec2], rooms: &[Vec<DVec2>]) -> f64 {
    let walls: Vec<creabim_core::Wall> = model
        .iter()
        .filter_map(|e| match &e.kind {
            ElementKind::Wall(w) if w.level == level => Some(w.clone()),
            _ => None,
        })
        .collect();
    let (mut all, mut hit) = (0usize, 0usize);
    grid(&[outline.to_vec()], |p| {
        if walls
            .iter()
            .any(|w| segment_distance(p, w.start, w.end) <= w.thickness / 2.0 + 0.02)
        {
            return;
        }
        all += 1;
        if rooms.iter().any(|r| polygon::contains(r, p)) {
            hit += 1;
        }
    });
    if all == 0 {
        0.0
    } else {
        hit as f64 / all as f64
    }
}

/// Each point of a grid over `regions` that lies in one of them.
fn grid(regions: &[Vec<DVec2>], mut f: impl FnMut(DVec2)) {
    let (lo, hi) = regions.iter().flatten().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    if lo.x > hi.x {
        return;
    }
    let size = hi - lo;
    let step = ((size.x * size.y) / 40_000.0).sqrt().max(0.05);
    let mut y = lo.y + step / 2.0;
    while y < hi.y {
        let mut x = lo.x + step / 2.0;
        while x < hi.x {
            let p = DVec2::new(x, y);
            if regions.iter().any(|r| polygon::contains(r, p)) {
                f(p);
            }
            x += step;
        }
        y += step;
    }
}

/// What share of `regions` lies within `reach` m of the inner face of
/// the outer walls of `level` (under the walls counts too), on a grid.
fn near_walls(model: &Model, level: ElementId, regions: &[Vec<DVec2>], reach: f64) -> f64 {
    let walls: Vec<creabim_core::Wall> = crate::sitefoot::outer_walls(model, level)
        .into_iter()
        .filter_map(|id| match model.get(id).map(|e| &e.kind) {
            Some(ElementKind::Wall(w)) => Some(w.clone()),
            _ => None,
        })
        .collect();
    if walls.is_empty() {
        return 1.0;
    }
    let (mut all, mut near) = (0usize, 0usize);
    grid(regions, |p| {
        all += 1;
        let d = walls
            .iter()
            .map(|w| segment_distance(p, w.start, w.end) - w.thickness / 2.0)
            .fold(f64::MAX, f64::min);
        if d <= reach {
            near += 1;
        }
    });
    if all == 0 {
        1.0
    } else {
        near as f64 / all as f64
    }
}

pub(crate) fn segment_distance(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let t = if ab.length_squared() < 1e-12 {
        0.0
    } else {
        ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
    };
    p.distance(a + ab * t)
}

/// A rectangle of area `area` with the proportions of `outline`: its
/// longer side first (Fragment multiplies them back).
fn rectangle(outline: &[DVec2], area: f64) -> (f64, f64) {
    let (lo, hi) = outline.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let long = (hi - lo).max_element();
    if outline.len() < 3 || long <= 1e-6 || area <= 0.0 {
        return (round3(area), 1.0);
    }
    let long = long.max(area.sqrt());
    (round3(long), round3(area / long))
}

/// (thickness)", the thickness in millimetres), and its thickness, mm.
fn build_up(
    model: &Model,
    e: &creabim_core::Element,
    th: Option<&thermal::Thermal>,
) -> (String, String, f64) {
    let name = assembly_of(model, e)
        .map(|(a, _)| a.name.clone())
        .unwrap_or_default();
    let Some(th) = th else {
        return (name, String::new(), 0.0);
    };
    let layers: Vec<String> = th
        .layers
        .iter()
        .filter(|l| l.thickness > 0.0)
        .map(|l| format!("{} ({}[cm])", l.name, fmt(l.thickness * 1000.0)))
        .collect();
    let d: f64 = th.layers.iter().map(|l| l.thickness).sum::<f64>() * 1000.0;
    (name, layers.join(", "), round3(d))
}

/// An outer wall's outer face, from its left end to its right seen from
/// outside, corners met with the next outer walls'.
struct Face {
    wall: ElementId,
    a: DVec2,
    b: DVec2,
    /// Outwards.
    out: DVec2,
}

/// `room` tells whether a point is in a room on the level, and whether
/// that one is heated.
fn outer_faces(
    model: &Model,
    level: ElementId,
    inside: &dyn Fn(DVec2) -> Option<bool>,
) -> Vec<Face> {
    let outer = crate::sitefoot::outer_walls(model, level);
    let mut faces: Vec<(Face, creabim_core::Wall)> = vec![];
    // where along each wall from its start its heated part begins and
    // ends, where not at its ends
    let mut spans: Vec<(Option<f64>, Option<f64>)> = vec![];
    for id in outer {
        let Some(e) = model.get(id) else { continue };
        let ElementKind::Wall(w) = &e.kind else {
            continue;
        };
        if w.is_arc() {
            continue;
        }
        let d = (w.end - w.start).normalize_or_zero();
        let left = d.perp();
        // along it, which side the rooms are on and whether one of them
        // is heated
        let (mut plus, mut minus, mut warm) = (0, 0, false);
        for k in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let at = w.start.lerp(w.end, k);
            for (s, n) in [(1.0, &mut plus), (-1.0, &mut minus)] {
                if let Some(h) = inside(at + left * s * (w.thickness / 2.0 + 0.1)) {
                    *n += 1;
                    warm |= h;
                }
            }
        }
        if !warm || plus == minus {
            continue;
        }
        let out = if plus > minus { -left } else { left };
        let off = out * w.thickness / 2.0;
        // seen from outside, left to right: out = left of the run means
        // the run goes right to left
        let (a, b) = if out == left {
            (w.end + off, w.start + off)
        } else {
            (w.start + off, w.end + off)
        };
        // the part of it along heated rooms: a wall shared with a garage
        // counts only where the house is warm
        let len = w.start.distance(w.end);
        let steps = (len / 0.1).ceil().max(1.0) as usize;
        let warm_at: Vec<f64> = (0..=steps)
            .map(|k| len * k as f64 / steps as f64)
            .filter(|u| inside(w.start + d * *u - out * (w.thickness / 2.0 + 0.1)) == Some(true))
            .collect();
        let (u0, u1) = match (warm_at.first(), warm_at.last()) {
            (Some(u0), Some(u1)) => (*u0, *u1),
            _ => continue,
        };
        // within a wall's thickness of an end is the whole way there
        let reach = w.thickness + 0.3;
        let span = ((u0 > reach).then_some(u0), (u1 < len - reach).then_some(u1));
        faces.push((
            Face {
                wall: id,
                a,
                b,
                out,
            },
            w.clone(),
        ));
        spans.push(span);
    }
    // meet each end with the face of the wall joined there
    let n = faces.len();
    let mut ends: Vec<(DVec2, DVec2)> = faces.iter().map(|f| (f.0.a, f.0.b)).collect();
    for i in 0..n {
        let wi = &faces[i].1;
        for end in [0, 1] {
            let p = if end == 0 { faces[i].0.a } else { faces[i].0.b };
            let c = p - faces[i].0.out * wi.thickness / 2.0;
            let near = (0..n).filter(|j| *j != i).find(|j| {
                let wj = &faces[*j].1;
                let reach = (wi.thickness + wj.thickness) / 2.0 + 0.05;
                (wj.start.distance(c) < reach || wj.end.distance(c) < reach)
                    && faces[*j].0.out.dot(faces[i].0.out).abs() < 0.99
            });
            if let Some(j) = near {
                let (fi, fj) = (&faces[i].0, &faces[j].0);
                if let Some(x) = cross(fi.a, fi.b - fi.a, fj.a, fj.b - fj.a) {
                    if end == 0 {
                        ends[i].0 = x;
                    } else {
                        ends[i].1 = x;
                    }
                }
            }
        }
    }
    for (i, (f, w)) in faces.iter().enumerate() {
        let d = (w.end - w.start).normalize_or_zero();
        let at = |u: f64| w.start + d * u + f.out * w.thickness / 2.0;
        // a runs from the start unless the face runs end to start
        let reversed = f.out == d.perp();
        let (s0, s1) = spans[i];
        let from_start = if reversed {
            &mut ends[i].1
        } else {
            &mut ends[i].0
        };
        if let Some(u) = s0 {
            *from_start = at(u);
        }
        let to_end = if reversed {
            &mut ends[i].0
        } else {
            &mut ends[i].1
        };
        if let Some(u) = s1 {
            *to_end = at(u);
        }
    }
    faces
        .into_iter()
        .zip(ends)
        .map(|((f, _), (a, b))| Face { a, b, ..f })
        .collect()
}

/// Where the lines `p + t·d` and `q + s·e` cross.
fn cross(p: DVec2, d: DVec2, q: DVec2, e: DVec2) -> Option<DVec2> {
    let den = d.perp_dot(e);
    if den.abs() < 1e-9 {
        return None;
    }
    Some(p + d * ((q - p).perp_dot(e) / den))
}

fn round3(v: f64) -> f64 {
    // + 0.0: no "-0" in the file
    (v * 1000.0).round() / 1000.0 + 0.0
}

/// A number as Fragment's text fields hold it: "292.5", "117".
fn fmt(v: f64) -> String {
    let s = format!("{:.3}", round3(v));
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A JSON object that keeps its keys in the order they are put in, as
/// Fragment's form lists its fields (its own files keep that order).
#[derive(Clone, Debug, Default)]
pub struct Ordered(Vec<(String, Node)>);

#[derive(Clone, Debug)]
pub enum Node {
    Leaf(Value),
    Object(Ordered),
}

impl From<Value> for Node {
    fn from(v: Value) -> Self {
        Node::Leaf(v)
    }
}

impl From<Ordered> for Node {
    fn from(o: Ordered) -> Self {
        Node::Object(o)
    }
}

impl Ordered {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>, v: impl Into<Node>) {
        self.0.push((key.into(), v.into()));
    }

    /// `self` with `key` put in.
    pub fn with(mut self, key: impl Into<String>, v: impl Into<Node>) -> Self {
        self.insert(key, v);
        self
    }

    /// The object as JSON text.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }

    fn write(&self, out: &mut String) {
        out.push('{');
        for (i, (k, v)) in self.0.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&Value::from(k.as_str()).to_string());
            out.push(':');
            match v {
                Node::Leaf(v) => out.push_str(&v.to_string()),
                Node::Object(o) => o.write(out),
            }
        }
        out.push('}');
    }
}

fn field(kind: &str) -> Ordered {
    Ordered::new().with("type", Value::from(kind))
}
fn text(v: &str) -> Ordered {
    field("text").with("value", Value::from(v))
}
fn number(v: f64) -> Ordered {
    field("number").with("value", Value::from(fmt(v)))
}
fn tel(v: f64) -> Ordered {
    field("tel").with("value", json!(round3(v)))
}
fn select(index: i64, value: &str) -> Ordered {
    field("select-one")
        .with("text", json!({}))
        .with("index", Value::from(index))
        .with("value", Value::from(value))
}
fn checkbox(on: bool) -> Ordered {
    field("checkbox")
        .with("checked", Value::from(on))
        .with("value", Value::from("on"))
}
fn textarea(v: &str) -> Ordered {
    field("textarea").with("value", Value::from(v))
}

/// Fragment's orientation: H (horizontal) first, then N, NE … NW by
/// 45°, as its value (degrees, 360 for horizontal) and its index.
fn orientation(az: Option<f64>) -> Ordered {
    match az {
        None => select(0, "360"),
        Some(a) => {
            let k = ((a.rem_euclid(360.0) / 45.0).round() as i64) % 8;
            select(k + 1, &(k * 45).to_string())
        }
    }
}

/// Fragment's "Druh budovy" by the project's building use: rodinné domy,
/// bytové domy, administratívne budovy, školy, nemocnice, hotely a
/// reštaurácie, športové haly, obchody, in the order of its list.
pub fn building_kind(use_: &str) -> i64 {
    let u = use_.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| u.contains(x));
    if has(&["bytov", "apartment", "flats"]) {
        1
    } else if has(&["admin", "office", "kancel"]) {
        2
    } else if has(&["škol", "skol", "school"]) {
        3
    } else if has(&["nemoc", "hospital"]) {
        4
    } else if has(&["hotel", "reštaur", "restaur"]) {
        5
    } else if has(&["šport", "sport"]) {
        6
    } else if has(&["obchod", "shop", "retail"]) {
        7
    } else {
        0
    }
}

/// The project file Fragment's "Projektové hodnotenie" opens.
pub fn project_json(model: &Model, env: &Envelope) -> Ordered {
    let info = model
        .project_info()
        .map(|(_, p)| p.clone())
        .unwrap_or_default();
    let name = [&info.building_name, &info.name]
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_default();
    let designer = [&info.designer, &info.architect]
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_default();
    let popis = Ordered::new().with(
        "",
        Ordered::new()
            .with("nazov_stavby", text(&name))
            .with("adresa", text(&info.address))
            .with("investor", text(&info.client))
            .with("meno_projektanta", text(&designer))
            .with("firma", text(&info.office)),
    );
    let vnut = Ordered::new().with(
        "",
        Ordered::new().with(
            "standart_podmienky",
            field("radio").with("value", Value::from("on")),
        ),
    );
    // heated storeys
    let n_storeys = env.storeys.len();
    let area: f64 = env.storeys.iter().map(|s| s.area).sum();
    let volume: f64 = env.storeys.iter().map(|s| s.volume).sum();
    let avg_h = if area > 0.0 { volume / area } else { 0.0 };
    let kind = building_kind(&info.building_use);
    let mut plochy = Ordered::new();
    let mut objemy = Ordered::new();
    for (i, s) in env.storeys.iter().enumerate() {
        let k = i + 1;
        let (l, w) = (s.area, 1.0);
        plochy.insert(format!("meno_{k}"), text(&s.name));
        plochy.insert(format!("pocet_{k}"), number(1.0));
        plochy.insert(format!("dlzka_{k}"), number(l));
        plochy.insert(format!("sirka_{k}"), number(w));
        plochy.insert(format!("plocha_{k}"), number(s.area));
        plochy.insert(format!("inTemp_{k}"), number(20.0));
        objemy.insert(format!("omeno_{k}"), text(&s.name));
        objemy.insert(format!("opocet_{k}"), number(1.0));
        objemy.insert(format!("oplocha_{k}"), number(s.area));
        objemy.insert(format!("vyska_{k}"), number(s.height));
        objemy.insert(format!("objem_{k}"), number(s.volume));
        objemy.insert(format!("oinTemp_{k}"), number(20.0));
    }
    plochy.insert(
        "pocet_teplovymenna_plocha".to_string(),
        number(n_storeys as f64),
    );
    plochy.insert("celkova_teplovymenna_plocha".to_string(), number(area));
    objemy.insert(
        "pocet_vykurovany_objem".to_string(),
        number(n_storeys as f64),
    );
    objemy.insert("celkovy_vykurovany_objem".to_string(), number(volume));
    let vyhrievane = Ordered::new()
        .with(
            "podlazia",
            Ordered::new()
                .with("druh_budovy", select(kind, &kind.to_string()))
                .with("pocet_podlazi", number(n_storeys as f64))
                .with("priemerna_vyska_podlazi", number(avg_h))
                .with("bud_orient", number(0.0))
                .with("ucel_budovy", select(0, "0"))
                .with("VZrozmer", number(env.size[0]))
                .with("SJrozmer", number(env.size[1]))
                .with("Z_rozmer", number(env.size[2])),
        )
        .with("teple_plochy", plochy)
        .with("teple_objemy", objemy);
    // the surfaces and their openings
    let mut st = Ordered::new();
    let zero = stavitel_origin(&env.surfaces);
    let (mut sum_net, mut sum_bua, mut n_open, mut sum_open, mut sum_open_bua) =
        (0.0, 0.0, 0usize, 0.0, 0.0);
    for (i, s) in env.surfaces.iter().enumerate() {
        let k = i + 1;
        let code = s.kind.code();
        let u = s.u.unwrap_or(0.0);
        let net = s.net();
        let ua = u * net;
        st.insert(
            format!("druh_plochy_{k}"),
            select(code - 1, &code.to_string()),
        );
        st.insert(format!("meno_{k}"), text(&s.name));
        st.insert(format!("pocet_{k}"), tel(1.0));
        st.insert(format!("dlzka_{k}"), tel(s.length));
        st.insert(format!("fix_dlzka_{k}"), tel(1.0));
        st.insert(format!("sirka_{k}"), tel(s.width));
        // a drawn outline: as Fragment's builder fills it in ("z 3D")
        let drawn = s.place.is_some()
            && s.shape
                .as_ref()
                .is_some_and(|p| (3..=STAVITEL_POINTS).contains(&p.len()));
        let fix = if drawn { s.gross } else { 0.0 };
        st.insert(format!("fix_sirka_{k}"), tel(fix));
        st.insert(format!("orient_{k}"), orientation(s.azimuth));
        st.insert(format!("plocha_{k}"), tel(net));
        st.insert(format!("fix_plocha_{k}"), tel(fix));
        let tvar2d = match (&s.shape, &s.place) {
            (Some(poly), Some(p)) if drawn => {
                // the outline in the surface's own frame: x along its
                // direction, y away to its right seen from above (as the
                // rectangle's side AB), A first, padded to 12 corners by
                // repeating the last
                let e1 = DVec2::new(p.angle.cos(), p.angle.sin());
                let local: Vec<DVec2> = poly
                    .iter()
                    .map(|q| {
                        let d = *q - p.origin;
                        DVec2::new(d.dot(e1), -d.dot(e1.perp()))
                    })
                    .collect();
                let mut o = Ordered::new().with("vyber_tvar_plocha", Value::from("polygon"));
                for i in 0..STAVITEL_POINTS {
                    let q = local[i.min(local.len() - 1)];
                    let letter = (b'A' + i as u8) as char;
                    o.insert(format!("polygon_plocha_bod_{letter}x"), json!(round3(q.x)));
                    o.insert(format!("polygon_plocha_bod_{letter}y"), json!(round3(q.y)));
                }
                let obvod: f64 = (0..local.len())
                    .map(|i| local[i].distance(local[(i + 1) % local.len()]))
                    .sum();
                Some(
                    o.with(
                        "areas_perimeter",
                        Ordered::new()
                            .with("obsah", json!(round3(s.gross)))
                            .with("obvod", json!(round3(obvod))),
                    ),
                )
            }
            _ => None,
        };
        // Fragment takes a drawn shape's area from the builder ("z 3D")
        st.insert(format!("z3D_{k}"), checkbox(tvar2d.is_some()));
        let tvar2d = tvar2d.unwrap_or_else(|| {
            Ordered::new()
                .with("vyber_tvar_plocha", Value::from("obdlznik"))
                .with("obdlznik_plocha_usek_AyBy_By_Cy", json!(round3(s.width)))
                .with("obdlznik_plocha_usek_AxDx_Dx_Cx", json!(round3(s.length)))
                .with(
                    "areas_perimeter",
                    Ordered::new()
                        .with("obsah", json!(round3(s.gross)))
                        .with("obvod", json!(round3(2.0 * (s.length + s.width)))),
                )
        });
        let shape = Ordered::new().with("tvar2D", tvar2d).with(
            "tvar3D",
            Ordered::new().with("pole", Value::Array(vec![stavitel(s, zero)])),
        );
        st.insert(format!("tvar2D3D_{k}"), textarea(&shape.to_json()));
        st.insert(format!("u_{k}"), tel(u));
        st.insert(format!("fix_u_{k}"), tel(0.0));
        st.insert(format!("ua_{k}"), tel(ua));
        st.insert(format!("bx_{k}"), tel(1.0));
        st.insert(format!("bxua_{k}"), tel(ua));
        st.insert(format!("obal_{k}"), checkbox(s.kind.envelope()));
        let konst = json!({
            "Uval": s.u.map(round3),
            "Rval": s.r,
            "hrubka": s.thickness,
            "file": "",
            "konstrukcia": s.assembly,
            "sumarizacia": s.layers,
        });
        st.insert(format!("konstrukcia_{k}"), textarea(&konst.to_string()));
        let (mut a_open, mut bua_open) = (0.0, 0.0);
        for (j, o) in s.openings.iter().enumerate() {
            let m = j + 1;
            let uw = o.uw.unwrap_or(0.0);
            let a = o.area();
            let code = o.kind.code();
            st.insert(
                format!("druh_otvoru_{k}_{m}"),
                select(code - 1, &code.to_string()),
            );
            st.insert(format!("omeno_{k}_{m}"), text(&o.name));
            st.insert(format!("opocet_{k}_{m}"), tel(1.0));
            st.insert(format!("osirka_{k}_{m}"), tel(o.width));
            st.insert(format!("fix_osirka_{k}_{m}"), tel(0.0));
            st.insert(format!("ovyska_{k}_{m}"), tel(o.height));
            st.insert(format!("fix_ovyska_{k}_{m}"), tel(1.0));
            st.insert(format!("osklon_{k}_{m}"), tel(o.glass));
            st.insert(format!("oplocha_{k}_{m}"), tel(a));
            st.insert(format!("fix_oplocha_{k}_{m}"), tel(0.0));
            st.insert(format!("oz3D_{k}_{m}"), checkbox(true));
            let shape = json!({
                "vyber_tvar_otvory": "obdlznik",
                "rot_otvory": "0",
                "pole": [{"x": round3(o.x), "y": round3(o.y)}],
                "obdlznik_otvory_bod_Ax_Bx_Cx_Dx": 0,
                "obdlznik_otvory_bod_Ay_By_Cy_Dy": 0,
                "obdlznik_otvory_usek_AyBy_By_Cy": round3(o.height),
                "obdlznik_otvory_usek_AxDx_Dx_Cx": round3(o.width),
                "area_perimeter": {"obsah": round3(a), "obvod": round3(2.0 * (o.width + o.height))},
            });
            st.insert(format!("tvar2D_{k}_{m}"), textarea(&shape.to_string()));
            st.insert(format!("ou_{k}_{m}"), tel(uw));
            st.insert(format!("oua_{k}_{m}"), tel(uw * a));
            st.insert(format!("obx_{k}_{m}"), tel(1.0));
            st.insert(format!("obxua_{k}_{m}"), tel(uw * a));
            st.insert(
                format!("osolar_{k}_{m}"),
                checkbox(o.kind != ApertureKind::Door),
            );
            st.insert(format!("okonstrukcia_{k}_{m}"), textarea(""));
            a_open += a;
            bua_open += uw * a;
        }
        st.insert(format!("pocet_otvory_{k}"), tel(s.openings.len() as f64));
        st.insert(format!("celkova_plocha_otvory_{k}"), tel(a_open));
        st.insert(format!("celkovo_bxua_otvory_{k}"), tel(bua_open));
        sum_net += net;
        sum_bua += ua;
        n_open += s.openings.len();
        sum_open += a_open;
        sum_open_bua += bua_open;
    }
    st.insert("pocet_steny".to_string(), tel(env.surfaces.len() as f64));
    st.insert("celkova_plocha_panely".to_string(), tel(sum_net));
    st.insert("celkovo_bxua".to_string(), tel(sum_bua));
    st.insert("sumar_pocet_otvory".to_string(), tel(n_open as f64));
    st.insert("celkova_plocha_vsetky_otvory".to_string(), tel(sum_open));
    st.insert("celkovo_bxua_vsetky_otvory".to_string(), tel(sum_open_bua));
    st.insert("celkovo_plocha_obalky".to_string(), tel(sum_net + sum_open));
    st.insert(
        "celkovo_bxua_vsetko".to_string(),
        tel(sum_bua + sum_open_bua),
    );
    // Fragment opens only a file with all its sections ("the project does
    // not belong to this application" otherwise): the location and the
    // results are left empty for it to fill
    Ordered::new()
        .with("popis_zakazky", popis)
        .with(
            "vonk_okraj_podmienky",
            Ordered::new().with("", outside(place(&info))),
        )
        .with("vnut_okraj_podmienky", vnut)
        .with("vyhrievane_plochy", vyhrievane)
        .with("Skladba", Ordered::new().with("stavby", st))
        .with(
            "tepelno_technicke",
            Ordered::new().with("hodnotenie", {
                let mut h = ventilation(volume, kind, &recuperation::recovery(model)).0;
                h.insert(
                    "txt_popis_budovy",
                    textarea(&crate::fragmentdesc::building_description(model, env, kind).0),
                );
                h
            }),
        )
        .with(
            "cenove_hodnotenie",
            Ordered::new().with("vypocet", Ordered::new()),
        )
        .with("__setup", json!({"absoluteKompasAngle": 0}))
}

/// The plan corners of a placed surface.
fn corners_of(s: &Surface, p: &Place) -> Vec<DVec2> {
    let e1 = DVec2::new(p.angle.cos(), p.angle.sin());
    if p.horizontal {
        // the width runs to −perp of the length (Fragment's shape turned
        // flat by +90° about X)
        let w = -e1.perp() * s.width;
        vec![
            p.origin,
            p.origin + e1 * s.length,
            p.origin + w,
            p.origin + e1 * s.length + w,
        ]
    } else {
        vec![p.origin, p.origin + e1 * s.length]
    }
}

/// Where Fragment's 3D builder starts: the plan's west and north edge
/// (its x runs east, its z south) and the lowest surface's bottom.
fn stavitel_origin(surfaces: &[Surface]) -> (DVec2, f64) {
    let mut lo_x = f64::MAX;
    let mut hi_y = f64::MIN;
    let mut base = f64::MAX;
    for s in surfaces {
        if let Some(p) = &s.place {
            for c in corners_of(s, p) {
                lo_x = lo_x.min(c.x);
                hi_y = hi_y.max(c.y);
            }
            base = base.min(p.base);
        }
    }
    if base == f64::MAX {
        return (DVec2::ZERO, 0.0);
    }
    (DVec2::new(lo_x, hi_y), base)
}

/// A surface as Fragment's 3D builder ("Stavitel") places it: three.js
/// position (x east, y up, z south, m) and rotation. A wall's shape lies
/// in its x–y plane and turns about y to its plan direction; a floor's
/// lies flat by +90° about x and turns about z.
fn stavitel(s: &Surface, zero: (DVec2, f64)) -> Value {
    let color = match s.kind {
        SurfaceKind::InnerWall => "#ffff80",
        SurfaceKind::UnderUnheated | SurfaceKind::InnerUp => "#80ffff",
        k if k.horizontal() => "#808000",
        _ => "#00ff00",
    };
    let Some(p) = &s.place else {
        let flat = if s.kind.horizontal() {
            std::f64::consts::FRAC_PI_2
        } else {
            0.0
        };
        return json!({
            "color": color,
            "position": {"x": 0, "y": 0, "z": 0},
            "rotation": {"_x": flat, "_y": 0, "_z": 0, "order": "XYZ"},
        });
    };
    let at = p.origin - zero.0;
    let (rx, ry, rz) = if p.horizontal {
        (std::f64::consts::FRAC_PI_2, 0.0, 0.0 - p.angle + 0.0)
    } else {
        (0.0, p.angle, 0.0)
    };
    json!({
        "color": color,
        "position": {"x": round3(at.x), "y": round3(p.base - zero.1), "z": round3(-at.y)},
        "rotation": {"_x": rx, "_y": ry, "_z": rz, "order": "XYZ"},
    })
}

/// The obec of Fragment's lists the project's information names: the
/// cadastral area first, then the town of the postal address, the site
/// name and the climate locality; an okres they mention tells same-named
/// obce apart.
pub fn place(info: &creabim_core::ProjectInfo) -> Option<&'static fragmentplace::Obec> {
    fragmentplace::find(
        &[
            &info.cadastre,
            &info.address,
            &info.site_name,
            &info.climate_site,
        ],
        &[
            &info.address,
            &info.climate_site,
            &info.cadastre,
            &info.site_name,
        ],
    )
}

/// Fragment's "Vonkajšie okrajové podmienky" for an obec, as Fragment
/// fills them in when the obec is picked; empty without one (the user
/// picks it in Fragment).
fn outside(obec: Option<&fragmentplace::Obec>) -> Ordered {
    let Some(o) = obec else {
        return Ordered::new();
    };
    let mut v = Ordered::new()
        .with("kraj", select(o.kraj_index as i64, o.kraj))
        .with("okres", select(o.okres_index as i64, o.okres))
        .with("valal", select(o.index as i64, o.value))
        .with("search_query", text(""))
        .with(
            "obec_search_reasults",
            field("select-one")
                .with("index", Value::from(-1))
                .with("value", Value::from("")),
        )
        .with("vonk_podm_switch", checkbox(false))
        .with(
            "vypoctove_oblasti",
            select(o.region_index() as i64, &o.region.to_string()),
        )
        .with("nadmorska_vyska", number(o.altitude))
        .with("vonk_teplota", number(o.temperature()));
    if let Some(h) = o.humidity() {
        v.insert("vonk_vlhkost", number(h));
    }
    v
}

/// Primary energy factors of vyhl. 364/2012 Z. z. as amended by 385/2026
/// Z. z. (in force from 1. 1. 2027), príloha 2: the total one
/// and its non-renewable part. The indicator is the total primary energy (§ 2
/// ods. 1), yet príloha 4 (step 14) and príloha 5 (note 14) compare the
/// non-renewable one with the classes: both are shown, the total one leads.
/// Ambient energy a heat pump takes counts in neither: it is renewable
/// energy made on site, which the adjusted delivered energy leaves out
/// (príloha 4, steps 11 and 13, table 8 row 12).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrimaryFactor {
    pub total: f64,
    pub non_renewable: f64,
}

/// Electricity from the grid.
pub const PRIMARY_ELECTRICITY: PrimaryFactor = PrimaryFactor {
    total: 2.756,
    non_renewable: 2.104,
};

/// Wood: logs, chips, pellets.
pub const PRIMARY_WOOD: PrimaryFactor = PrimaryFactor {
    total: 1.001,
    non_renewable: 0.0,
};

/// The most of the yearly heating need a warm-air fireplace outside the
/// built-in heating may cover (príloha 3, pozn. g)).
pub const STOVE_MAX_SHARE: f64 = 0.2;

/// What a stove burns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoveFuel {
    Logs,
    Pellets,
}

impl StoveFuel {
    pub const ALL: [StoveFuel; 2] = [StoveFuel::Logs, StoveFuel::Pellets];

    pub fn label(self) -> &'static str {
        match self {
            StoveFuel::Logs => "kusové drevo",
            StoveFuel::Pellets => "drevené pelety",
        }
    }

    /// Príloha 2's calorific value, kWh/kg.
    pub fn calorific(self) -> f64 {
        match self {
            StoveFuel::Logs => 3.19,
            StoveFuel::Pellets => 4.72,
        }
    }

    /// Príloha 2's efficiency of transformation and distribution, used
    /// where the maker's data sheet of the stove gives none.
    pub fn efficiency(self) -> f64 {
        match self {
            StoveFuel::Logs => 0.70,
            StoveFuel::Pellets => 0.86,
        }
    }
}

/// A stove beside the main heat source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stove {
    pub fuel: StoveFuel,
    /// Heat input in the fuel, kW.
    pub input_kw: f64,
    /// Efficiency 0–1.
    pub efficiency: f64,
    /// Share of the yearly heating need it is meant to cover, 0–1.
    pub share: f64,
    /// Heated floor area of the rooms it heats, m².
    pub area: f64,
    /// Part of the built-in heating (a water jacket into the radiators):
    /// pozn. g) does not limit it.
    pub built_in: bool,
}

impl Stove {
    /// A wood stove of 6 kW outside the built-in heating, at the most it
    /// may count.
    pub fn new(building_area: f64) -> Self {
        Self {
            fuel: StoveFuel::Logs,
            input_kw: 6.0,
            efficiency: StoveFuel::Logs.efficiency(),
            share: STOVE_MAX_SHARE,
            area: building_area,
            built_in: false,
        }
    }

    /// The share that counts: outside the built-in heating at most 20 %,
    /// and no more than the part of the building it heats.
    pub fn counted_share(&self, building_area: f64) -> f64 {
        let share = self.share.clamp(0.0, 1.0);
        if self.built_in {
            return share;
        }
        let part = if building_area > 0.0 {
            (self.area / building_area).clamp(0.0, 1.0)
        } else {
            0.0
        };
        share.min(STOVE_MAX_SHARE).min(part)
    }

    /// Of a heating need, kWh/(m²·a): what the stove covers and the energy
    /// in the wood that takes.
    pub fn split(&self, need: f64, building_area: f64) -> (f64, f64) {
        if need <= 0.0 || self.efficiency <= 0.0 {
            return (0.0, 0.0);
        }
        let heat = need * self.counted_share(building_area);
        (round3(heat), round3(heat / self.efficiency))
    }

    /// Hours a year at full input to burn `fuel` kWh/(m²·a).
    pub fn hours(&self, fuel: f64, building_area: f64) -> Option<f64> {
        (self.input_kw > 0.0).then_some(fuel * building_area / self.input_kw)
    }
}

/// Fragment's normative air change rate n, 1/h ("normatívna z
/// hygienického kritéria"; vyhl. 364/2012 Z. z. v znení 35/2020,
/// pozn. q): at least 0,5 an hour).
pub const AIR_CHANGE: f64 = 0.5;

/// Fragment's normative share of inside air bi in the gross heated
/// volume: 0,75 new family houses, 0,8 other buildings.
pub fn inside_air(kind: i64) -> f64 {
    if kind == 0 {
        0.75
    } else {
        0.8
    }
}

/// Fragment's ventilation inputs for the heat recovery the model holds,
/// and what it says of them. Fragment takes the heat loss by ventilation
/// as H_v = n · 0,333 · bi · V_b · (i + r · (1 − η)), i = 1 − r: r is
/// the share of the air change that passes the units' exchangers (their
/// balanced flow over n · bi · V_b), η their efficiency.
pub fn ventilation(volume: f64, kind: i64, rec: &recuperation::Recovery) -> (Ordered, Vec<String>) {
    let mut o = Ordered::new();
    let mut notes = vec![];
    let air = AIR_CHANGE * inside_air(kind) * volume;
    if rec.flow <= 0.0 || air <= 0.0 {
        if rec.room_units + rec.central > 0 {
            notes.push(
                "Rekuperácia: jednotky v modeli nemajú prietok – podiel výmeny rekuperáciou ostáva 0."
                    .to_string(),
            );
        }
        return (o, notes);
    }
    let bi = inside_air(kind);
    // Fragment's own bi radio, so that its V(fe.podiel_vnutorneho_vzduchu)
    // is the bi the share below is taken with
    o.insert(
        "podiel_vnutorneho_vzduchu_ExaktNormat",
        field("radio").with("value", Value::from("normativ")),
    );
    o.insert(
        "podiel_vnutorneho_vzduchu_Normat",
        field("radio").with("value", Value::from(fmt(bi))),
    );
    // units moving more air than the normative change: Fragment's exact
    // n ("Intenzita výmeny vzduchu – Exaktne"), n = Q / (bi · V_b), the
    // whole change through the exchangers (George 2026-12-08: the number
    // of units must show in PEHA)
    let n = if rec.flow > air + 1e-9 {
        let n = rec.flow / (bi * volume);
        o.insert(
            "Intenzita_vymeny_vzduchu_ExaktNormat",
            field("radio").with("value", Value::from("exaktne")),
        );
        o.insert("Intenzita_vymeny_vzduchu_Exaktne", number(n));
        o.insert("Intenzita_vymeny_vzduchu", number(n));
        Some(n)
    } else {
        None
    };
    let r = (rec.flow / air).min(1.0);
    o.insert(
        "pomerRekuperacia_ExaktNormat",
        field("radio").with("value", Value::from("exaktne")),
    );
    o.insert("pomerRekuperacia_Exaktne", number(r));
    o.insert("pomerRekuperacia", number(r));
    o.insert("pomerInfiltracia", number(1.0 - round3(r)));
    match rec.efficiency {
        Some(eta) => {
            o.insert("ucinnostRekuperacia", number(eta));
            let fmt = |v: f64| fmt(v).replace('.', ",");
            notes.push(match n {
                None => format!(
                    "Rekuperácia: {} m³/h z {} m³/h výmeny vzduchu (n {} · bi {} · Vb {} m³) → podiel r = {}, účinnosť η = {}.",
                    fmt(rec.flow),
                    fmt(air),
                    fmt(AIR_CHANGE),
                    fmt(bi),
                    fmt(volume),
                    fmt(r),
                    fmt(eta)
                ),
                Some(n) => format!(
                    "Rekuperácia: {} m³/h je viac ako normatívna výmena {} m³/h (n {} · bi {} · Vb {} m³) → intenzita výmeny n = {} 1/h (Exaktne), podiel r = 1, účinnosť η = {}.",
                    fmt(rec.flow),
                    fmt(air),
                    fmt(AIR_CHANGE),
                    fmt(bi),
                    fmt(volume),
                    fmt(n),
                    fmt(eta)
                ),
            });
        }
        None => notes.push(format!(
            "Rekuperácia: podiel r = {} zapísaný; účinnosť η jednotky nie je v katalógu – zadaj ju vo Fragmente.",
            fmt(r).replace('.', ",")
        )),
    }
    notes.extend(rec.notes.iter().cloned());
    (o, notes)
}

/// Whether a building kind rates forced ventilation and cooling (vyhl.
/// 364/2012 Z. z. v znení 385/2026 Z. z., príloha 3, table C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VentRating {
    /// "nehodnotí sa": the fans' and cooling's electricity count nowhere.
    NotRated,
    /// "nie je určené": no scale of its own, the energy still counts.
    NoScale,
    /// A scale of its own; counts when the cooled and forced-ventilated
    /// rooms make up at least 80 % of the floor area (pozn. b)).
    Rated,
}

/// Energy classes of table F, best first; over E it is F. The first limit
/// is A0+'s, which also asks for 20 % more renewable energy made on site
/// than the building needs (príloha 5, note 15), so the number alone gives A0.
pub const CLASSES: [&str; 9] = ["A0", "A0", "A", "A1", "B", "C", "D", "E", "F"];

/// What vyhl. 364/2012 Z. z. (v znení 385/2026 Z. z.), príloha 3 rates for
/// one of Fragment's building kinds ([`building_kind`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rating {
    /// Name as the decree's tables write it.
    pub name: &'static str,
    /// Table F, primárna energia: the upper limits of [`CLASSES`] but the
    /// last, kWh/(m²·a).
    pub limits: [f64; 8],
    /// Table C, nútené vetranie a chladenie.
    pub ventilation: VentRating,
    /// Table D, osvetlenie: rodinné and bytové domy "nehodnotí sa".
    pub lighting: bool,
}

impl Rating {
    /// The class of a total primary energy, kWh/(m²·a).
    pub fn class(&self, qp: f64) -> &'static str {
        let at = self.limits.iter().position(|l| qp <= *l);
        CLASSES[at.unwrap_or(self.limits.len())]
    }

    /// Upper limit of A0, the zero-emission building.
    pub fn a0(&self) -> f64 {
        self.limits[1]
    }

    /// Upper limit of A, the nearly zero-energy building.
    pub fn a(&self) -> f64 {
        self.limits[2]
    }
}

/// [`Rating`] of a building kind 0–7 (other numbers: a family house).
pub fn rating(kind: i64) -> Rating {
    use VentRating::*;
    let r = |name, limits, ventilation, lighting| Rating {
        name,
        limits,
        ventilation,
        lighting,
    };
    match kind {
        1 => r(
            "bytové domy",
            [23.0, 29.0, 32.0, 63.0, 126.0, 189.0, 252.0, 315.0],
            NotRated,
            false,
        ),
        2 => r(
            "administratívne budovy",
            [44.0, 55.0, 61.0, 122.0, 244.0, 366.0, 488.0, 610.0],
            Rated,
            true,
        ),
        3 => r(
            "budovy škôl a školských zariadení",
            [25.0, 31.0, 34.0, 68.0, 136.0, 204.0, 272.0, 340.0],
            NoScale,
            true,
        ),
        4 => r(
            "budovy nemocníc",
            [70.0, 88.0, 98.0, 196.0, 392.0, 588.0, 784.0, 980.0],
            Rated,
            true,
        ),
        5 => r(
            "budovy hotelov a reštaurácií",
            [59.0, 74.0, 82.0, 164.0, 328.0, 492.0, 656.0, 820.0],
            Rated,
            true,
        ),
        6 => r(
            "športové haly a iné budovy určené na šport",
            [33.0, 41.0, 46.0, 92.0, 184.0, 276.0, 368.0, 460.0],
            NoScale,
            true,
        ),
        7 => r(
            "budovy pre veľkoobchodné a maloobchodné služby",
            [77.0, 96.0, 107.0, 214.0, 428.0, 642.0, 856.0, 1070.0],
            Rated,
            true,
        ),
        _ => r(
            "rodinné domy",
            [39.0, 49.0, 54.0, 108.0, 216.0, 324.0, 432.0, 540.0],
            NotRated,
            false,
        ),
    }
}

/// One line for the export's notes: what the building kind rates.
pub fn rating_note(kind: i64) -> String {
    let r = rating(kind);
    let mut rated = vec!["vykurovanie", "príprava teplej vody"];
    match r.ventilation {
        VentRating::NotRated => {}
        VentRating::NoScale => rated.push("nútené vetranie a chladenie (bez vlastnej škály)"),
        VentRating::Rated => rated.push(
            "nútené vetranie a chladenie (ak chladené a nútene vetrané miestnosti majú ≥ 80 % podlahovej plochy)",
        ),
    }
    if r.lighting {
        rated.push("osvetlenie");
    }
    let mut out = format!(
        "Druh budovy: {} – hodnotí sa {}; A0 ≤ {} kWh/(m²a), A ≤ {}, A1 ≤ {} (celková primárna energia, vyhl. 364/2012 Z. z. v znení 385/2026 Z. z., príloha 3).",
        r.name,
        rated.join(", "),
        fmt(r.a0()),
        fmt(r.a()),
        fmt(r.limits[3])
    );
    let mut not = vec![];
    if r.ventilation == VentRating::NotRated {
        not.push("chladenie a vetranie");
    }
    if !r.lighting {
        not.push("osvetlenie");
    }
    if !not.is_empty() {
        out.push_str(&format!(
            " Riadky {} sa nehodnotia – v tabuľke 30 Fragmentu nechaj 0; rekuperácia sa prejaví len v potrebe tepla na vykurovanie.",
            not.join(" a ")
        ));
    }
    out
}

/// The project file, as text, and what it could not tell.
pub fn export(model: &Model) -> (String, Vec<String>) {
    let env = envelope(model);
    let mut warnings = env.warnings.clone();
    let volume: f64 = env.storeys.iter().map(|s| s.volume).sum();
    let use_ = model
        .project_info()
        .map(|(_, p)| p.building_use.clone())
        .unwrap_or_default();
    let info = model
        .project_info()
        .map(|(_, p)| p.clone())
        .unwrap_or_default();
    warnings.push(match place(&info) {
        Some(o) => format!(
            "Fragment: {} (okres {}), oblasť {}, {} m n. m., θe {} °C – vybrané z Informácií o projekte.",
            o.name,
            o.okres_name,
            o.region,
            fmt(o.altitude),
            fmt(o.temperature())
        ),
        None => "Fragment: obec z Informácií o projekte (katastrálne územie, adresa) sa v zozname Fragmentu nenašla – vyber Kraj, Okres a Obec vo Fragmente.".to_string(),
    });
    warnings.push(rating_note(building_kind(&use_)));
    warnings.extend(ventilation(volume, building_kind(&use_), &recuperation::recovery(model)).1);
    warnings.extend(crate::fragmentdesc::building_description(model, &env, building_kind(&use_)).1);
    (project_json(model, &env).to_json(), warnings)
}

/// How heat or hot water is made, by the rows of Fragment's own table
/// "Transformačné koeficienty" (its factor of transformation and
/// distribution, for electricity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Generator {
    HpAirWaterRadiators,
    HpAirWaterLowTemp,
    HpAirAir,
    HpGroundRadiators,
    HpGroundLowTemp,
    HpWaterRadiators,
    HpWaterLowTemp,
    /// Electric heating or an electric water heater.
    Electric,
}

impl Generator {
    pub const ALL: [Generator; 8] = [
        Generator::HpAirWaterLowTemp,
        Generator::HpAirWaterRadiators,
        Generator::HpAirAir,
        Generator::HpGroundLowTemp,
        Generator::HpGroundRadiators,
        Generator::HpWaterLowTemp,
        Generator::HpWaterRadiators,
        Generator::Electric,
    ];

    /// Its row in Fragment's table.
    pub fn label(self) -> &'static str {
        match self {
            Generator::HpAirWaterRadiators => {
                "tepelné čerpadlo vzduch-voda / radiátorové vykurovanie"
            }
            Generator::HpAirWaterLowTemp => {
                "tepelné čerpadlo vzduch-voda / nízkoteplotné vykurovanie"
            }
            Generator::HpAirAir => "tepelné čerpadlo vzduch-vzduch",
            Generator::HpGroundRadiators => "tepelné čerpadlo zem-voda / radiátorové vykurovanie",
            Generator::HpGroundLowTemp => "tepelné čerpadlo zem-voda / nízkoteplotné vykurovanie",
            Generator::HpWaterRadiators => "tepelné čerpadlo voda-voda / radiátorové vykurovanie",
            Generator::HpWaterLowTemp => "tepelné čerpadlo voda-voda / nízkoteplotné vykurovanie",
            Generator::Electric => "elektrické vykurovanie / elektrický ohrev pitnej vody",
        }
    }

    /// Efficiency of transformation and distribution, vyhl. 385/2026 Z. z.,
    /// príloha 2 (Fragment's own table had 2,9 for air to air).
    pub fn factor(self) -> f64 {
        match self {
            Generator::HpAirWaterRadiators => 2.6,
            Generator::HpAirWaterLowTemp | Generator::HpGroundRadiators => 2.9,
            // SCOP, pozn. k)
            Generator::HpAirAir => 4.0,
            Generator::HpGroundLowTemp | Generator::HpWaterRadiators => 3.4,
            Generator::HpWaterLowTemp => 3.9,
            Generator::Electric => 0.99,
        }
    }

    pub fn heat_pump(self) -> bool {
        self != Generator::Electric
    }
}

/// One row of Fragment's table 30 ("Potreba primárnej energie budovy")
/// for a need of `need` kWh/(m²·a) met by `g` with factor `factor`: the
/// electricity it takes and, for a heat pump, the ambient energy that
/// makes up the rest of the need (column "Energetický nosič n (aj
/// energia prostredia – tepelné čerpadlo)"); every other column 0.
pub fn table30_row(need: f64, g: Generator, factor: f64) -> (f64, f64) {
    if need <= 0.0 || factor <= 0.0 {
        return (0.0, 0.0);
    }
    let el = need / factor;
    let ambient = if g.heat_pump() {
        (need - el).max(0.0)
    } else {
        0.0
    };
    (round3(el), round3(ambient))
}

/// What the model says heats the building and its water: an air-to-water
/// heat pump's outdoor unit (on low temperature where a room has underfloor
/// heating), its indoor unit with a cylinder or a cylinder beside it for
/// the water. None where the model holds no heat pump.
pub fn generators(model: &Model) -> (Option<Generator>, Option<Generator>) {
    let names: Vec<&str> = model
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Object(_)))
        .map(|e| e.name.as_str())
        .collect();
    // the generic outdoor unit, or a Midea M thermal Arctic one
    let hp = names.iter().any(|n| {
        n.contains("Tepelné čerpadlo vzduch–voda")
            || (n.contains("Midea") && n.contains("vonkajšia jednotka"))
    });
    if !hp {
        return (None, None);
    }
    let ufh = model
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Room(r) if r.ufh.is_some()));
    let heating = if ufh {
        Generator::HpAirWaterLowTemp
    } else {
        Generator::HpAirWaterRadiators
    };
    let water = names
        .iter()
        .any(|n| n.contains("so zásobníkom TV") || n.starts_with("Zásobník TV"))
        .then_some(Generator::HpAirWaterRadiators);
    (Some(heating), water)
}

/// The stove the model tells of: a chimney for solid fuel with the rated
/// heat input of what is connected to it given. Its efficiency is
/// príloha 2's until the maker's is typed; it heats `building_area` until
/// the rooms' area is typed.
pub fn stove(model: &Model, building_area: f64) -> Option<Stove> {
    model.iter().find_map(|e| {
        let ElementKind::Part(p) = &e.kind else {
            return None;
        };
        let c = p.chimney.as_ref()?;
        (c.fuel == creabim_core::chimney::Fuel::Solid && c.input_kw > 0).then(|| Stove {
            input_kw: f64::from(c.input_kw),
            ..Stove::new(building_area)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::{Document, Element, Room, Transaction};

    /// The layered sample house with a living room on each storey and a
    /// garage-less ground floor: rooms filling each storey.
    /// [`house`] with every window and door Uw 0,6.
    fn house_for_file() -> Model {
        let mut doc = Document::from_model(house());
        let mut tx = Transaction::new("Uw");
        for before in doc.model().iter() {
            if let ElementKind::Opening(_) = &before.kind {
                let mut after = before.clone();
                if let ElementKind::Opening(o) = &mut after.kind {
                    o.performance = Some(creabim_core::joinery::Performance {
                        uw: Some(0.6),
                        ..Default::default()
                    });
                }
                tx = tx.replace(before.clone(), after);
            }
        }
        doc.commit(tx).unwrap();
        doc.model().clone()
    }

    fn house() -> Model {
        let mut doc = Document::from_model(creabim_core::sample::layered_house());
        let mut tx = Transaction::new("rooms");
        let ground = doc
            .model()
            .levels()
            .min_by(|a, b| a.1.elevation.total_cmp(&b.1.elevation))
            .unwrap()
            .0
            .id;
        for (e, _) in doc.model().levels() {
            let mut r = Room::new(e.id, DVec2::new(7.5, 3.0));
            r.number = format!("{}.01", e.name.len());
            tx = tx.insert(Element::new("Obývacia izba", ElementKind::Room(r)));
        }
        // a garage beside the living room on the ground floor
        tx = tx.insert(Element::new(
            "Garáž",
            ElementKind::Room(Room::new(ground, DVec2::new(3.0, 3.0))),
        ));
        // every material a λ: insulation 0,04, the rest 0,8 W/(m·K)
        for before in doc.model().iter() {
            if let ElementKind::Material(m) = &before.kind {
                if m.lambda.is_none() {
                    let mut after = before.clone();
                    if let ElementKind::Material(m) = &mut after.kind {
                        m.lambda = Some(if before.name.contains("Insulation") {
                            0.04
                        } else {
                            0.8
                        });
                    }
                    tx = tx.replace(before.clone(), after);
                }
            }
        }
        doc.commit(tx).unwrap();
        doc.model().clone()
    }

    #[test]
    fn the_envelope_has_walls_on_every_side_a_floor_and_a_top() {
        let m = house();
        let env = envelope(&m);
        assert!(!env.storeys.is_empty(), "{env:#?}");
        let walls: Vec<&Surface> = env
            .surfaces
            .iter()
            .filter(|s| s.kind == SurfaceKind::OuterWall)
            .collect();
        assert!(walls.len() >= 4, "{:#?}", env.surfaces);
        // the four directions of a box
        let mut dirs: Vec<i64> = walls
            .iter()
            .map(|s| (s.azimuth.unwrap() / 90.0).round() as i64 % 4)
            .collect();
        dirs.sort();
        dirs.dedup();
        assert_eq!(dirs, vec![0, 1, 2, 3]);
        // outer faces meet at the corners: the outer perimeter of one
        // storey is more than the centrelines'
        assert!(walls.iter().all(|s| s.length > 0.0 && s.width > 2.0));
        assert!(walls.iter().any(|s| !s.openings.is_empty()));
        // a window is mostly glass inside its frame, a solid door none
        for o in env.surfaces.iter().flat_map(|s| &s.openings) {
            match o.kind {
                ApertureKind::Window => assert!(o.glass > 50.0 && o.glass < 100.0, "{o:?}"),
                ApertureKind::Door => assert_eq!(o.glass, 0.0, "{o:?}"),
                ApertureKind::GlazedDoor => {}
            }
        }
        // a floor on the ground, split by the 2 m strip, and something on top
        let floor: f64 = env
            .surfaces
            .iter()
            .filter(|s| matches!(s.kind, SurfaceKind::FloorEdge | SurfaceKind::FloorOther))
            .map(|s| s.gross)
            .sum();
        assert!(floor > 10.0, "{:#?}", env.surfaces);
        assert!(env
            .surfaces
            .iter()
            .any(|s| s.kind == SurfaceKind::FloorEdge));
        assert!(env.surfaces.iter().any(|s| matches!(
            s.kind,
            SurfaceKind::Roof | SurfaceKind::UnderUnheated | SurfaceKind::OuterWall
        ) && s.kind.horizontal()
            || s.kind == SurfaceKind::Roof));
    }

    #[test]
    fn stavitel_places_every_surface() {
        // George 2026-12-06: every wall was stacked at 0/0/0 in Stavitel
        let m = house_for_file();
        let env = envelope(&m);
        let zero = stavitel_origin(&env.surfaces);
        let mut seen = vec![];
        for s in &env.surfaces {
            assert!(s.place.is_some(), "{} has no place", s.name);
            let v = stavitel(s, zero);
            let p = &v["position"];
            let at = (
                p["x"].as_f64().unwrap(),
                p["y"].as_f64().unwrap(),
                p["z"].as_f64().unwrap(),
            );
            assert!(at.0 >= -1e-6 && at.2 >= -1e-6 && at.1 >= -1e-6, "{at:?}");
            if !s.kind.horizontal() {
                seen.push((at, v["rotation"]["_y"].as_f64().unwrap()));
            }
        }
        // the outer walls start at different corners and face 4 ways
        let mut turns: Vec<i64> = seen
            .iter()
            .map(|s| (s.1.to_degrees().round() as i64).rem_euclid(360))
            .collect();
        turns.sort();
        turns.dedup();
        assert!(turns.len() >= 4, "{turns:?}");
        let mut starts: Vec<String> = seen.iter().map(|s| format!("{:?}", s.0)).collect();
        starts.sort();
        starts.dedup();
        assert!(starts.len() >= 4, "{starts:?}");
    }

    #[test]
    fn the_file_is_fragments_form() {
        let m = house_for_file();
        let (text, _) = export(&m);
        let v: Value = serde_json::from_str(&text).unwrap();
        // every section of Fragment's, in its order, or it refuses the file
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys.len(), 8);
        for k in [
            "popis_zakazky",
            "vonk_okraj_podmienky",
            "vnut_okraj_podmienky",
            "vyhrievane_plochy",
            "Skladba",
            "tepelno_technicke",
            "cenove_hodnotenie",
            "__setup",
        ] {
            assert!(v.get(k).is_some(), "{k}");
        }
        let st = &v["Skladba"]["stavby"];
        let n = st["pocet_steny"]["value"].as_f64().unwrap() as usize;
        assert!(n >= 6);
        for k in 1..=n {
            let d = &st[format!("druh_plochy_{k}")];
            assert_eq!(d["type"], "select-one");
            let code: i64 = d["value"].as_str().unwrap().parse().unwrap();
            assert_eq!(d["index"].as_i64().unwrap(), code - 1);
            assert!((1..=12).contains(&code));
            let konst: Value =
                serde_json::from_str(st[format!("konstrukcia_{k}")]["value"].as_str().unwrap())
                    .unwrap();
            assert!(konst.get("Uval").is_some());
            let orient = &st[format!("orient_{k}")];
            let o: i64 = orient["value"].as_str().unwrap().parse().unwrap();
            assert!(o == 360 || o % 45 == 0);
        }
        // in the form's order, as Fragment's own files
        assert!(text.starts_with(r#"{"popis_zakazky":{"":{"nazov_stavby":{"type":"text","value":"#));
        let skladba = &text[text.find("\"Skladba\"").unwrap()..];
        assert!(skladba.find("druh_plochy_1").unwrap() < skladba.find("meno_1").unwrap());
        assert_eq!(st["ou_1_1"]["value"], 0.6);
        assert!(st["osklon_1_1"]["value"].as_f64().unwrap() > 50.0);
        // numbers of the form are text, of the table numbers
        assert!(v["vyhrievane_plochy"]["podlazia"]["pocet_podlazi"]["value"].is_string());
        assert!(st["dlzka_1"]["value"].is_number());
    }

    /// George 2026-12-08: in Fragment's builder the ceiling looked
    /// unfinished (equal-area rectangles at the outline's corner). RD
    /// Baláž's main ceiling has 14 corners: cut into pieces of ≤ 12
    /// corners, the same area, drawn as "voľný polygón".
    #[test]
    fn ceilings_go_to_the_builder_in_their_true_shape() {
        let v = |x: f64, y: f64| DVec2::new(x, y);
        let ceiling = [
            v(-0.15, 12.0),
            v(-0.15, -0.15),
            v(7.75, -0.15),
            v(7.75, 3.237),
            v(9.613, 3.237),
            v(9.613, -0.15),
            v(14.825, -0.15),
            v(14.825, 12.0),
            v(9.588, 12.0),
            v(9.588, 9.688),
            v(8.463, 9.688),
            v(8.463, 6.862),
            v(5.5, 6.863),
            v(5.5, 12.0),
        ];
        let area = |p: &[DVec2]| polygon::signed_area2(p).abs() / 2.0;
        let pieces = stavitel_pieces(&ceiling, 3).expect("pieces");
        assert!(pieces.len() >= 2);
        assert!(pieces.iter().all(|p| p.len() <= STAVITEL_POINTS));
        let sum: f64 = pieces.iter().map(|p| area(p)).sum();
        assert!((sum - area(&ceiling)).abs() < 1e-6, "{sum}");
        // a rectangle stays one piece without corners on its straight runs
        let r = clean_outline(&[
            v(0.0, 0.0),
            v(2.0, 0.0),
            v(4.0, 0.0),
            v(4.0, 3.0),
            v(0.0, 3.0),
        ]);
        assert_eq!(r.len(), 4);
        // in the file: a horizontal surface with its outline is a polygon
        // of 12 points in its own frame, its area from the builder
        // (a flat roof: a pitched one keeps its rectangle of the sloped area)
        let mut doc = Document::from_model(house_for_file());
        let mut tx = Transaction::new("flat");
        for before in doc.model().iter() {
            if let ElementKind::Roof(_) = &before.kind {
                let mut after = before.clone();
                if let ElementKind::Roof(r) = &mut after.kind {
                    r.shape = creabim_core::RoofShape::Flat;
                }
                tx = tx.replace(before.clone(), after);
            }
        }
        doc.commit(tx).unwrap();
        let m = doc.model().clone();
        let env = envelope(&m);
        let drawn: Vec<&Surface> = env.surfaces.iter().filter(|s| s.shape.is_some()).collect();
        assert!(!drawn.is_empty());
        for s in &drawn {
            let poly = s.shape.as_ref().unwrap();
            assert!((area(poly) - s.gross).abs() < 1e-6);
        }
        let text = project_json(&m, &env).to_json();
        assert!(text.contains(r#"vyber_tvar_plocha\":\"polygon"#));
        assert!(text.contains(r#"polygon_plocha_bod_Lx"#));
    }

    /// George 2026-12-08: floors are drawn slab by slab for their
    /// finishes, ceilings for their boards; Fragment gets one floor and
    /// one ceiling per storey, U weighted by area (Σ U·A kept), the
    /// ceiling's tiles joined into one outline.
    #[test]
    fn the_building_description_goes_to_its_field() {
        let m = house_for_file();
        let (text, _) = export(&m);
        let v: Value = serde_json::from_str(&text).unwrap();
        let d = v["tepelno_technicke"]["hodnotenie"]["txt_popis_budovy"].clone();
        assert_eq!(d["type"], "textarea");
        let d = d["value"].as_str().unwrap();
        assert!(d.starts_with("Novostavba"), "{d}");
        assert!(d.contains("Podlažnosť:"), "{d}");
        assert!(d.contains("obvodová stena U = "), "{d}");
        assert!(d.contains("okná Uw = 0,60"), "{d}");
    }

    #[test]
    fn floors_and_ceilings_of_a_storey_go_to_fragment_as_one() {
        let v = |x: f64, y: f64| DVec2::new(x, y);
        // RD Baláž's three ceilings, edge to edge (1 mm apart at 6,862/6,863)
        let tiles = vec![
            vec![
                v(-0.15, 12.0),
                v(-0.15, -0.15),
                v(7.75, -0.15),
                v(7.75, 3.237),
                v(9.613, 3.237),
                v(9.613, -0.15),
                v(14.825, -0.15),
                v(14.825, 12.0),
                v(9.588, 12.0),
                v(9.588, 9.688),
                v(8.463, 9.688),
                v(8.463, 6.862),
                v(5.5, 6.863),
                v(5.5, 12.0),
            ],
            vec![
                v(7.75, -0.15),
                v(9.613, -0.15),
                v(9.613, 3.237),
                v(7.75, 3.237),
            ],
            vec![
                v(9.588, 12.0),
                v(5.5, 12.0),
                v(5.5, 6.863),
                v(8.463, 6.862),
                v(8.463, 9.688),
                v(9.588, 9.688),
            ],
        ];
        let whole = union_outline(&tiles).expect("one outline");
        assert_eq!(whole.len(), 4, "{whole:?}");
        let area = polygon::signed_area2(&whole).abs() / 2.0;
        assert!((area - 14.975 * 12.15).abs() < 0.01, "{area}");
        // two apart: no single outline
        let apart = vec![
            vec![v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0)],
            vec![v(2.0, 0.0), v(3.0, 0.0), v(3.0, 1.0), v(2.0, 1.0)],
        ];
        assert!(union_outline(&apart).is_none());
        // merging: two floors of one storey, U 0,25 on 30 m², 0,20 on 10 m²
        let floor = |u: f64, a: f64, x: f64| Surface {
            kind: SurfaceKind::FloorOther,
            name: "Slab".into(),
            storey: "1. NP".into(),
            length: 0.0,
            width: 0.0,
            gross: a,
            azimuth: None,
            u: Some(u),
            r: Some(1.0 / u - 0.21),
            thickness: 500.0,
            assembly: format!("Podlaha U {u}"),
            layers: String::new(),
            openings: vec![],
            place: Some(Place {
                origin: DVec2::ZERO,
                angle: 0.0,
                base: 0.0,
                horizontal: true,
            }),
            shape: None,
            regions: vec![vec![v(x, 0.0), v(x + 1.0, 0.0), v(x + 1.0, 1.0), v(x, 1.0)]],
            drawable: false,
        };
        let mut env = Envelope {
            surfaces: vec![floor(0.25, 30.0, 0.0), floor(0.20, 10.0, 1.0)],
            ..Default::default()
        };
        merge_horizontal(&mut env);
        assert_eq!(env.surfaces.len(), 1);
        let s = &env.surfaces[0];
        assert_eq!(s.name, "Podlaha 1. NP");
        assert!((s.gross - 40.0).abs() < 1e-9);
        // Σ U·A = 0,25·30 + 0,20·10 = 9,5 → U = 0,2375
        assert!((s.u.unwrap() - 0.2375).abs() < 1e-9);
        assert!((s.r.unwrap() - (1.0 / 0.2375 - 0.21)).abs() < 1e-9);
        assert!(s.assembly.starts_with("Vážený priemer"), "{}", s.assembly);
        draw_horizontal(&mut env);
        assert!(env.surfaces[0].place.is_some());
    }

    /// George 2026-12-30: a 6 kW wood stove beside the heat pump.
    #[test]
    fn a_stove_covers_a_limited_share_of_the_heating() {
        let mut s = Stove {
            fuel: StoveFuel::Logs,
            input_kw: 6.0,
            efficiency: 0.8,
            share: 0.3,
            area: 60.0,
            built_in: false,
        };
        // 20 % of 70 = 14, 14 / 0,8 = 17,5 kWh/(m²·a) in the wood
        assert_eq!(s.split(70.0, 150.0), (14.0, 17.5));
        assert_eq!(s.hours(17.5, 150.0), Some(437.5));
        // it heats only a tenth of the house
        s.area = 15.0;
        assert_eq!(s.split(70.0, 150.0).0, 7.0);
        // a water jacket in the heating: no limit
        s.built_in = true;
        assert_eq!(s.split(70.0, 150.0).0, 21.0);
        s.efficiency = 0.0;
        assert_eq!(s.split(70.0, 150.0), (0.0, 0.0));
    }

    /// vyhl. 364/2012 Z. z. v znení 385/2026 Z. z., príloha 3: tables C, D
    /// and F (slov-lex ZZ 2026/385, 20270101_5925396-2.pdf).
    #[test]
    fn building_kinds_rate_what_the_decree_rates() {
        let rd = rating(building_kind("Rodinný dom"));
        assert_eq!(
            (rd.a0(), rd.a(), rd.ventilation, rd.lighting),
            (49.0, 54.0, VentRating::NotRated, false)
        );
        let bd = rating(building_kind("Bytový dom"));
        assert_eq!(
            (bd.a0(), bd.ventilation, bd.lighting),
            (29.0, VentRating::NotRated, false)
        );
        assert_eq!(
            rating(building_kind("administratívna budova")).ventilation,
            VentRating::Rated
        );
        assert_eq!(
            rating(building_kind("základná škola")).ventilation,
            VentRating::NoScale
        );
        assert_eq!(rating(7).a0(), 96.0);
        assert_eq!(rd.class(39.0), "A0");
        assert_eq!(rd.class(49.001), "A");
        assert_eq!(rd.class(77.0), "A1");
        assert_eq!(rd.class(541.0), "F");
        // A0 is 10 % under A (§ 4 ods. 6), each limit over the last
        for k in 0..8 {
            let r = rating(k);
            assert!((r.a0() - 0.9 * r.a()).abs() <= 0.5, "{r:?}");
            assert!(r.limits.windows(2).all(|w| w[0] < w[1]), "{r:?}");
        }
        let note = rating_note(0);
        assert!(
            note.contains("chladenie a vetranie a osvetlenie sa nehodnotia"),
            "{note}"
        );
        assert!(note.contains("A0 ≤ 49"), "{note}");
        assert!(!rating_note(2).contains("nehodnotia"));
    }

    #[test]
    fn heat_recovery_goes_into_fragments_ventilation_inputs() {
        // a pair of room units in the living room, 2 × 25 m³/h at η 0,72,
        // in a family house of 406,234 m³: n · bi · Vb = 0,5 · 0,75 · 406,234
        let rec = recuperation::Recovery {
            flow: 50.0,
            efficiency: Some(0.72),
            fan_w: Some(17.0),
            room_units: 2,
            ..Default::default()
        };
        let (o, notes) = ventilation(406.234, 0, &rec);
        let text = o.to_json();
        let r: f64 = 50.0 / (0.5 * 0.75 * 406.234);
        assert!((r - 0.3282).abs() < 1e-4);
        assert!(
            text.contains(r#""pomerRekuperacia_ExaktNormat":{"type":"radio","value":"exaktne"}"#),
            "{text}"
        );
        assert!(
            text.contains(r#""pomerRekuperacia":{"type":"number","value":"0.328"}"#),
            "{text}"
        );
        assert!(
            text.contains(r#""pomerInfiltracia":{"type":"number","value":"0.672"}"#),
            "{text}"
        );
        assert!(
            text.contains(r#""ucinnostRekuperacia":{"type":"number","value":"0.72"}"#),
            "{text}"
        );
        assert!(notes[0].contains("r = 0,328"), "{notes:?}");
        // normative n kept, Fragment's bi radio set to the bi used
        assert!(!text.contains("Intenzita_vymeny_vzduchu"), "{text}");
        assert!(
            text.contains(r#""podiel_vnutorneho_vzduchu_Normat":{"type":"radio","value":"0.75"}"#),
            "{text}"
        );
        // 10 units, 250 m³/h > 152,338 m³/h: exact n = 250 / (0,75 · 406,234)
        let rec = recuperation::Recovery {
            flow: 250.0,
            efficiency: Some(0.72),
            room_units: 10,
            ..Default::default()
        };
        let (o, notes) = ventilation(406.234, 0, &rec);
        let text = o.to_json();
        let n: f64 = 250.0 / (0.75 * 406.234);
        assert!((n - 0.8205).abs() < 1e-4);
        assert!(
            text.contains(
                r#""Intenzita_vymeny_vzduchu_ExaktNormat":{"type":"radio","value":"exaktne"}"#
            ),
            "{text}"
        );
        assert!(
            text.contains(
                r#""Intenzita_vymeny_vzduchu_Exaktne":{"type":"number","value":"0.821"}"#
            ),
            "{text}"
        );
        assert!(
            text.contains(r#""pomerRekuperacia":{"type":"number","value":"1"}"#),
            "{text}"
        );
        assert!(notes[0].contains("n = 0,821"), "{notes:?}");
        // Fragment's H_v = n · 0,333 · bi · V · (i + r(1 − η)) = 0,333 · Q · (1 − η)
        let hv = n * 0.333 * 0.75 * 406.234 * (1.0 - 0.72);
        assert!((hv - 0.333 * 250.0 * 0.28).abs() < 1e-9);
        // no units: Fragment's own (natural ventilation, r 0) stays
        let (o, notes) = ventilation(406.234, 0, &recuperation::Recovery::default());
        assert_eq!(o.to_json(), "{}");
        assert!(notes.is_empty());
        // efficiency unknown: the share goes, η is left to the user
        let rec = recuperation::Recovery {
            flow: 120.0,
            central: 1,
            ..Default::default()
        };
        let (o, notes) = ventilation(406.234, 0, &rec);
        assert!(!o.to_json().contains("ucinnostRekuperacia"));
        assert!(notes[0].contains("zadaj ju vo Fragmente"), "{notes:?}");
    }

    #[test]
    fn orientation_and_kinds_follow_fragments_lists() {
        let o = |a| serde_json::from_str::<Value>(&orientation(a).to_json()).unwrap();
        assert_eq!(o(None)["value"], "360");
        assert_eq!(o(Some(270.0))["index"], 7);
        assert_eq!(o(Some(0.0))["index"], 1);
        assert_eq!(o(Some(359.0))["value"], "0");
        assert_eq!(SurfaceKind::FloorEdge.abbr(), "PV1");
        assert_eq!(SurfaceKind::ground_wall(1.0), SurfaceKind::GroundWall2);
        assert_eq!(ApertureKind::GlazedDoor.code(), 3);
        // George's sample: 108,92 kWh/(m²a) by an air-to-water heat pump on
        // underfloor heating, Fragment's factor 2,9
        let g = Generator::HpAirWaterLowTemp;
        assert_eq!(table30_row(108.92, g, g.factor()), (37.559, 71.361));
        assert_eq!(table30_row(10.0, Generator::Electric, 0.99), (10.101, 0.0));
    }
}
