//! The values a tag can show of its element (George 2026-12-25: a tag on
//! any element, with the choice of what it describes): each of
//! [`TagField`] read live from the model, written as drawings write it.
//! Only what the element itself says is given; a field it has no exact
//! value for is not offered.

use creabim_core::annotation::{signed_level, BOTTOM_EDGE, TOP_EDGE};
use creabim_core::footing::FootingKind;
use creabim_core::parts::Form;
use creabim_core::tagfield::TagField;
use creabim_core::words::tr;
use creabim_core::{Element, ElementId, ElementKind, Model, NumberKind};

/// The fields element `id` has a value for, with it, in [`TagField::ALL`]'s
/// order.
pub fn available(model: &Model, id: ElementId) -> Vec<(TagField, String)> {
    let Some(e) = model.get(id) else {
        return vec![];
    };
    // a room's tag has its own fields
    if matches!(e.kind, ElementKind::Room(_)) {
        return vec![];
    }
    TagField::ALL
        .into_iter()
        .filter_map(|f| Some((f, value(model, e, f)?)))
        .collect()
}

/// What a tag on `id` showing `fields` reads, a line each in their order;
/// none when the element has none of them.
pub fn text(model: &Model, id: ElementId, fields: &[TagField]) -> Option<String> {
    let e = model.get(id)?;
    let lines: Vec<String> = fields
        .iter()
        .filter_map(|f| {
            let v = value(model, e, *f)?;
            // (a build-up keeps its line a layer)
            Some(if *f == TagField::Layers {
                v
            } else {
                wrapped(&v)
            })
        })
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// A long description broken between words into lines of about `LINE`
/// letters, so its tag is a block and not one line across the drawing.
fn wrapped(s: &str) -> String {
    const LINE: usize = 36;
    let mut out = String::new();
    let mut n = 0;
    for word in s.split(' ') {
        let w = word.chars().count();
        if n > 0 {
            if n + 1 + w > LINE {
                out.push('\n');
                n = 0;
            } else {
                out.push(' ');
                n += 1;
            }
        }
        out.push_str(word);
        n += w;
    }
    out
}

/// What a tag reads on an element with no text of its own kind's: a
/// chimney with its flues and outer size (no maker's name, which is there
/// to pick), a valve by its kind, a sheet-metal item by its mark (K-1),
/// anything else by its name.
pub(crate) fn usual(model: &Model, e: &Element) -> String {
    match &e.kind {
        ElementKind::Part(p) if p.chimney.is_some() && !p.void => {
            let mut s = tr("Chimney");
            for f in [TagField::Flue, TagField::Size] {
                if let Some(v) = value(model, e, f) {
                    s.push('\n');
                    s.push_str(&v);
                }
            }
            s
        }
        ElementKind::Valve(_) => {
            value(model, e, TagField::Type).map_or_else(|| tr(&e.name), |v| wrapped(&v))
        }
        ElementKind::Flashing(_) => value(model, e, TagField::Mark)
            .or_else(|| value(model, e, TagField::Type).map(|v| wrapped(&v)))
            .unwrap_or_else(|| tr(&e.name)),
        _ => tr(&e.name),
    }
}

/// A footing's size: a strip's width × depth, a pad's width × length ×
/// depth, a pile's diameter and length.
pub(crate) fn footing_size(model: &Model, f: &creabim_core::footing::Footing) -> String {
    let n = |m: f64| creabim_core::write_number(model, NumberKind::Tags, None, m);
    match f.kind {
        FootingKind::Strip => format!("{} × {}", n(f.width), n(f.thickness)),
        FootingKind::Pad => format!("{} × {} × {}", n(f.width), n(f.length), n(f.thickness)),
        FootingKind::Pile => format!("Ø {} L {}", n(f.width), n(f.thickness)),
    }
}

/// The storey `e` stands on.
fn level(model: &Model, e: &Element) -> Option<ElementId> {
    match &e.kind {
        ElementKind::Wall(w) => Some(w.level),
        ElementKind::Slab(s) => Some(s.level),
        ElementKind::Ceiling(c) => Some(c.level),
        ElementKind::Object(o) => Some(o.level),
        ElementKind::Shaft(s) => Some(s.level),
        ElementKind::FreeMesh(m) => m.level,
        ElementKind::Opening(o) => level(model, model.get(o.host)?),
        ElementKind::Valve(v) => level(model, model.get(v.pipe)?),
        k => creabim_core::members::level_of(k),
    }
}

/// The heights of the bottom and the top of `e` from ±0,000, m.
fn edges(model: &Model, e: &Element) -> Option<(f64, f64)> {
    let elevation = |l: ElementId| model.level(l).map_or(0.0, |l| l.elevation);
    let of_mesh = || {
        let (lo, hi) = crate::members::member_mesh(model, e)?.0.bounds()?;
        Some((lo.z as f64, hi.z as f64))
    };
    match &e.kind {
        ElementKind::Wall(w) => {
            let z0 = elevation(w.level) + w.base_offset;
            Some((z0, crate::framing::top(model, e.id)?))
        }
        ElementKind::Opening(o) => {
            let ElementKind::Wall(w) = &model.get(o.host)?.kind else {
                return None;
            };
            let z0 = elevation(w.level) + w.base_offset + o.sill;
            Some((z0, z0 + o.height))
        }
        // (a sloped slab has no one height)
        ElementKind::Slab(s) if s.slope.is_none() => {
            let top = s.top(elevation(s.level));
            Some((top - s.thickness, top))
        }
        ElementKind::Ceiling(c) => Some(c.span(model)),
        ElementKind::Shaft(s) => Some(s.span(model)),
        ElementKind::Column(c) => Some(c.span(model)),
        // a chimney's or an upright extrusion's own height, without the
        // chimney's head
        ElementKind::Part(p) if !p.void => match &p.form {
            Form::Extrusion {
                base,
                height,
                plane: None,
                ..
            } => {
                let z0 = elevation(p.level) + base;
                Some((z0, z0 + height))
            }
            _ => of_mesh(),
        },
        ElementKind::Object(_) => {
            let mut z = creabim_core::objects::model_parts(model, e)
                .into_iter()
                .flat_map(|(m, _)| m.vertices)
                .map(|v| v.z);
            let first = z.next()?;
            Some(z.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v))))
        }
        ElementKind::Beam(_)
        | ElementKind::Roof(_)
        | ElementKind::Stair(_)
        | ElementKind::Footing(_)
        | ElementKind::RetainingWall(_) => of_mesh(),
        _ => None,
    }
}

/// Is `e`'s volume by its sizes the exact one? A wall under a sloped top,
/// a profile that is no full rectangle or a stair's steps are not.
fn plain_volume(e: &Element) -> bool {
    e.free.is_none()
        && match &e.kind {
            ElementKind::Wall(w) => w.attach_top.is_empty() && w.shape.is_none(),
            ElementKind::Beam(b) => {
                creabim_core::framing::of(e).is_none() && b.lintel.is_none() && b.piece.is_none()
            }
            ElementKind::Slab(_)
            | ElementKind::Column(_)
            | ElementKind::Footing(_)
            | ElementKind::RetainingWall(_)
            | ElementKind::Ceiling(_)
            | ElementKind::FreeMesh(_) => true,
            ElementKind::Part(p) => p.chimney.is_some(),
            _ => false,
        }
}

/// `field` of `e` as its tag writes it; none when `e` has no such thing.
pub fn value(model: &Model, e: &Element, field: TagField) -> Option<String> {
    let n = |m: f64| creabim_core::write_number(model, NumberKind::Tags, None, m);
    let with = |key: &str, m: f64| (m > 1e-6).then(|| tr(key).replace("{}", &n(m)));
    let comma = |s: String| s.replace('.', ",");
    let name_of = |id: Option<ElementId>| Some(model.get(id?)?.name.clone());
    let assembly = || creabim_core::assembly_of(model, e);
    let chimney = match &e.kind {
        ElementKind::Part(p) if !p.void => p.chimney.as_ref(),
        _ => None,
    };
    let text = match field {
        TagField::Mark => match &e.kind {
            ElementKind::Beam(_) | ElementKind::Column(_)
                if creabim_core::framing::of(e).is_some() =>
            {
                creabim_core::framing::mark_of(model, e.id)?.0
            }
            ElementKind::Beam(_) => crate::structural::beam_mark(model, e.id)
                .or_else(|| creabim_core::marks::mark_of(model, e.id))?,
            ElementKind::Valve(_) => crate::mep::air_positions(model)
                .iter()
                .find(|p| p.valves.contains(&e.id))
                .map(|p| p.label())
                .or_else(|| creabim_core::marks::mark_of(model, e.id))?,
            // its row in the list of sheet-metal work (K-1)
            ElementKind::Flashing(_) => creabim_core::flashing::mark_of(model, e.id)
                .or_else(|| creabim_core::marks::mark_of(model, e.id))?,
            _ => creabim_core::marks::mark_of(model, e.id)?,
        },
        TagField::Name => tr(&e.name),
        TagField::Type => match &e.kind {
            ElementKind::Part(_) => chimney?.name(),
            ElementKind::Pipe(p) => creabim_services::pipe_types::by_id(&p.pipe_type)?
                .name
                .clone(),
            ElementKind::Valve(v) => creabim_core::mep::valve_kind(&v.kind)?.name.to_string(),
            ElementKind::Flashing(f) => f.description(),
            ElementKind::Fence(f) => tr(f.kind()?.label),
            ElementKind::RoofWindow(w) => format!("{} {}", w.series, w.size).trim().to_string(),
            // (one with a build-up of its own is not built as its type says)
            _ => e
                .of_type
                .as_ref()
                .filter(|t| !t.overrides.contains(&creabim_core::types::Param::Assembly))
                .and_then(|t| name_of(Some(t.id)))
                .or_else(|| assembly().map(|(a, _)| a.name.clone()))?,
        },
        TagField::Material => match &e.kind {
            ElementKind::Flashing(f) => f.material.clone(),
            // (a layered one has its build-up)
            _ if assembly().is_some() => return None,
            _ => creabim_core::material_of(model, e)?.0.name.clone(),
        },
        TagField::Layers => {
            assembly()?;
            crate::annotate::material_text(model, e.id)
        }
        TagField::Size => match &e.kind {
            ElementKind::Part(_) => chimney?.size(),
            ElementKind::Column(_) | ElementKind::Beam(_)
                if creabim_core::framing::of(e).is_some() =>
            {
                creabim_core::framing::mark_of(model, e.id)?.1
            }
            ElementKind::Column(c) => {
                let units = creabim_core::units::number_format(model, NumberKind::Tags, None)
                    .units(&model.units());
                c.profile.label_in(&units)
            }
            ElementKind::Beam(b) => format!("{} × {}", n(b.width), n(b.depth)),
            ElementKind::Opening(o) => format!("{} × {}", n(o.width), n(o.height)),
            ElementKind::RoofWindow(w) => format!("{} × {}", n(w.width), n(w.length)),
            ElementKind::Footing(f) => footing_size(model, f),
            ElementKind::Object(_) => {
                let s = creabim_core::objects::type_of(model, e)?.size();
                format!("{} × {} × {}", n(s.x), n(s.y), n(s.z))
            }
            ElementKind::Pipe(p) => creabim_services::pipe_types::by_id(&p.pipe_type)?
                .size_label(p.nominal_mm, p.height_mm),
            _ => return None,
        },
        TagField::Flue => {
            let c = chimney?;
            let t = c.kind();
            let d = if t.flue2 > 0 {
                format!("Ø{} + Ø{}", t.flue, t.flue2)
            } else {
                format!("Ø{}", t.flue)
            };
            tr("flue {}").replace("{}", &d)
        }
        TagField::Thickness => {
            let t = match &e.kind {
                ElementKind::Wall(w) => w.thickness,
                ElementKind::Slab(s) => s.thickness,
                ElementKind::Roof(r) => r.thickness,
                ElementKind::Ceiling(c) => c.thickness,
                ElementKind::Soffit(s) => s.total(model),
                ElementKind::RetainingWall(w) => w.thickness,
                ElementKind::Site(s) => match &s.form {
                    creabim_core::site::SiteForm::Area { thickness, .. } => *thickness,
                    _ => return None,
                },
                _ => return None,
            };
            with("thk. {}", t)?
        }
        TagField::Width => {
            let w = match &e.kind {
                ElementKind::Opening(o) => o.width,
                ElementKind::Stair(s) => s.width,
                ElementKind::Escalator(x) => x.width,
                ElementKind::Dormer(d) => d.width,
                ElementKind::RoofWindow(w) => w.width,
                _ => return None,
            };
            with("w. {}", w)?
        }
        TagField::Height => {
            let h = match &e.kind {
                // the height a wall was given; under a sloped top it has
                // no one height
                ElementKind::Wall(w) if w.attach_top.is_empty() && w.shape.is_none() => w.height,
                ElementKind::Opening(o) => o.height,
                ElementKind::Column(c) => c.height_in(model),
                ElementKind::Stair(s) => s.rise(model),
                ElementKind::Railing(r) => r.height,
                ElementKind::Fence(f) => f.top(),
                ElementKind::RetainingWall(w) if w.height_end.is_none() => w.height,
                ElementKind::Site(s) => match &s.form {
                    creabim_core::site::SiteForm::Plant { height, .. } => *height,
                    _ => return None,
                },
                ElementKind::Part(_) | ElementKind::Shaft(_) => {
                    let (a, b) = edges(model, e)?;
                    b - a
                }
                _ => return None,
            };
            with("h. {}", h)?
        }
        TagField::Length => {
            let l = match &e.kind {
                ElementKind::Pipe(p) => p.length(),
                ElementKind::Wall(w) => w.length(),
                ElementKind::Beam(b) => b.length(),
                ElementKind::Flashing(f) => match &f.item {
                    creabim_core::flashing::FlashingItem::Gutter(g) => g.length(),
                    _ => return None,
                },
                ElementKind::Railing(_)
                | ElementKind::Fence(_)
                | ElementKind::RetainingWall(_)
                | ElementKind::Footing(_) => creabim_core::takeoff::whole_of(model, e)?.length,
                _ => return None,
            };
            with("len. {}", l)?
        }
        TagField::Area => {
            let a = match &e.kind {
                ElementKind::Opening(o) => o.area(),
                ElementKind::Wall(_) if !plain_volume(e) => return None,
                ElementKind::Wall(_)
                | ElementKind::Slab(_)
                | ElementKind::Roof(_)
                | ElementKind::Ceiling(_)
                | ElementKind::RoofWindow(_)
                    if e.free.is_none() =>
                {
                    creabim_core::takeoff::whole_of(model, e)?.area
                }
                ElementKind::Site(s) => match &s.form {
                    creabim_core::site::SiteForm::Area {
                        boundary, holes, ..
                    } => {
                        let of =
                            |p: &[glam::DVec2]| creabim_core::polygon::signed_area2(p).abs() / 2.0;
                        of(boundary) - holes.iter().map(|h| of(h)).sum::<f64>()
                    }
                    _ => return None,
                },
                _ => return None,
            };
            if a < 1e-6 {
                return None;
            }
            format!("A = {}", comma(model.units().area(a)))
        }
        TagField::Volume => {
            if !plain_volume(e) {
                return None;
            }
            let v = creabim_core::takeoff::whole_of(model, e)?.volume;
            if v < 1e-6 {
                return None;
            }
            format!("V = {}", comma(model.units().volume(v)))
        }
        TagField::Weight => {
            let kg = match &e.kind {
                // a chimney and a pipe by the maker's weight of a metre
                ElementKind::Part(_) => {
                    let (a, b) = edges(model, e)?;
                    chimney?.kind().kg_m * (b - a)
                }
                ElementKind::Pipe(p) => {
                    creabim_services::pipe_types::by_id(&p.pipe_type)?.kg_per_m(p.nominal_mm)?
                        * p.length()
                }
                // one material of a known density
                _ if plain_volume(e) && assembly().is_none() => {
                    creabim_core::material_of(model, e)?.1.density?
                        * creabim_core::takeoff::whole_of(model, e)?.volume
                }
                _ => return None,
            };
            if kg < 0.05 {
                return None;
            }
            format!("m = {} kg", comma(format!("{kg:.1}")))
        }
        TagField::Slope => match &e.kind {
            ElementKind::Roof(r) if r.planes.is_none() => {
                format!("{}°", comma(format!("{}", (r.pitch * 10.0).round() / 10.0)))
            }
            ElementKind::Slab(s) => {
                format!("{} %", comma(format!("{:.1}", s.slope.as_ref()?.percent())))
            }
            ElementKind::Pipe(p) if !p.is_vertical() => {
                let run = p.start.truncate().distance(p.end.truncate());
                let fall = (p.start.z - p.end.z).abs() / run.max(1e-9) * 100.0;
                if fall < 0.05 {
                    return None;
                }
                format!("{} %", comma(format!("{fall:.1}")))
            }
            _ => return None,
        },
        TagField::Level => name_of(level(model, e))?,
        TagField::Top => format!("{TOP_EDGE}{}", signed_level(edges(model, e)?.1)),
        TagField::Bottom => format!("{BOTTOM_EDGE}{}", signed_level(edges(model, e)?.0)),
        TagField::Axis => {
            let ElementKind::Pipe(p) = &e.kind else {
                return None;
            };
            let z = model.level(p.level).map_or(0.0, |l| l.elevation);
            let (a, b) = (signed_level(z + p.start.z), signed_level(z + p.end.z));
            let both = if a == b { a } else { format!("{a} / {b}") };
            tr("axis {}").replace("{}", &both)
        }
        TagField::System => {
            let ElementKind::Pipe(p) = &e.kind else {
                return None;
            };
            tr(p.system_def()?.name)
        }
        TagField::Insulation => {
            let ElementKind::Pipe(p) = &e.kind else {
                return None;
            };
            let t = p.insulation();
            if t <= 0.0 {
                return None;
            }
            format!("{} {} mm", tr("insulation"), comma(format!("{t}")))
        }
        TagField::U => {
            let u = creabim_core::thermal::of_element(model, e)?.u?;
            format!("U = {} W/(m²·K)", creabim_core::thermal::shown(u))
        }
        TagField::Fire => match &e.kind {
            ElementKind::Opening(o) => o.door.as_ref()?.fire.as_ref()?.label(),
            _ => assembly()?.1.fire_resistance.clone(),
        },
    };
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_description_wraps_between_words() {
        assert_eq!(wrapped("DN 100 (110)"), "DN 100 (110)");
        let s = "Odkvapový žľab polkruhového tvaru z pozinkovaného plechu hr. 0,6 mm";
        let w = wrapped(s);
        assert!(w.lines().count() == 2 && w.lines().all(|l| l.chars().count() <= 36));
        assert_eq!(w.replace('\n', " "), s);
    }
}
