//! What a tag can show of the element it marks (George 2026-12-25: "len by
//! sa malo dať vybrať, čo popisuje ... aj viacej parametrov"). A tag lists
//! the fields it shows, a line each; one that lists none reads its host's
//! usual text. Each field's value is read live, in `creabim_geom`'s
//! `tagfields`; an element is offered only the fields it has.

use serde::{Deserialize, Serialize};

/// One thing a tag can show of its element (rooms have their own,
/// [`crate::room::RoomField`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TagField {
    /// Its ID: its mark (D01, P1), typed or numbered. It comes first
    /// (George 2026-12-25).
    Mark,
    Name,
    /// Its type, build-up or product.
    Type,
    Material,
    /// Its build-up, a line a layer.
    Layers,
    /// Its section or its outer size.
    Size,
    /// A chimney's flues.
    Flue,
    Thickness,
    Width,
    Height,
    Length,
    Area,
    Volume,
    Weight,
    /// A roof's or ramp's pitch, a drain's fall.
    Slope,
    Level,
    /// Its top edge from ±0,000.
    Top,
    /// Its bottom edge from ±0,000.
    Bottom,
    /// A pipe's axis from ±0,000.
    Axis,
    System,
    Insulation,
    /// The heat transfer coefficient U.
    U,
    Fire,
}

impl TagField {
    pub const ALL: [TagField; 23] = [
        TagField::Mark,
        TagField::Name,
        TagField::Type,
        TagField::Material,
        TagField::Layers,
        TagField::Size,
        TagField::Flue,
        TagField::Thickness,
        TagField::Width,
        TagField::Height,
        TagField::Length,
        TagField::Area,
        TagField::Volume,
        TagField::Weight,
        TagField::Slope,
        TagField::Level,
        TagField::Top,
        TagField::Bottom,
        TagField::Axis,
        TagField::System,
        TagField::Insulation,
        TagField::U,
        TagField::Fire,
    ];

    /// Pick `self` into `shows`, or drop it when it is there: the ID goes
    /// first, anything else last.
    pub fn toggle(self, shows: &mut Vec<TagField>) {
        if shows.contains(&self) {
            shows.retain(|x| *x != self);
        } else if self == TagField::Mark {
            shows.insert(0, self);
        } else {
            shows.push(self);
        }
    }

    /// Its name, a key the application translates (with a context, as the
    /// plain words mean other things elsewhere).
    pub fn label(self) -> &'static str {
        match self {
            TagField::Mark => "tag\u{4}Element ID (mark)",
            TagField::Name => "tag\u{4}Name",
            TagField::Type => "tag\u{4}Type or product",
            TagField::Material => "tag\u{4}Material",
            TagField::Layers => "tag\u{4}Build-up",
            TagField::Size => "tag\u{4}Size",
            TagField::Flue => "tag\u{4}Flue",
            TagField::Thickness => "tag\u{4}Thickness",
            TagField::Width => "tag\u{4}Width",
            TagField::Height => "tag\u{4}Height",
            TagField::Length => "tag\u{4}Length",
            TagField::Area => "tag\u{4}Area",
            TagField::Volume => "tag\u{4}Volume",
            TagField::Weight => "tag\u{4}Weight",
            TagField::Slope => "tag\u{4}Slope",
            TagField::Level => "tag\u{4}Storey",
            TagField::Top => "tag\u{4}Top edge",
            TagField::Bottom => "tag\u{4}Bottom edge",
            TagField::Axis => "tag\u{4}Axis height",
            TagField::System => "tag\u{4}System",
            TagField::Insulation => "tag\u{4}Insulation",
            TagField::U => "tag\u{4}U-value",
            TagField::Fire => "tag\u{4}Fire resistance",
        }
    }
}
