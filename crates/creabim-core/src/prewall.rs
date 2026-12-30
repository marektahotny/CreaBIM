//! The plasterboard pre-wall a wall-hung WC hangs on (George 2026-12-29:
//! "aby som nemusel pre predstenové WC vytvárať ručne predstenu z SDK"):
//! drawn with the WC, its concealed frame and cistern in it, of the usual
//! size or of its own: as far to the left and right of the pan as it is
//! to run, deeper to hide pipes behind the frame, higher up to the
//! ceiling. The pan and its connections move out with its face.
//!
//! Its boards and profiles go to the take-off ([`lines`]) and it is a
//! lining of its own in the data standard ([`crate::dss::prewall`]).
//!
//! It is held in the WC's object ([`crate::Object::prewall`]; none is the
//! usual size), whose shape is then its own ([`crate::Object::own`]). A WC
//! hung on a wall drawn by hand is another type of the catalogue.

use crate::catalogue::{fixtures, jika};
use crate::drywall::{self, System};
use crate::objects::{base_type_of, type_of, CatalogueObject, ObjectType};
use crate::takeoff::{Line, Quantity};
use crate::{Element, ElementId, ElementKind, Model, Transaction};
use serde::{Deserialize, Serialize};

/// The name of the pre-wall's parts in the WC's shape.
pub const PART: &str = "Pre-wall";

/// Its boards: two layers of 12.5 mm.
pub const BOARD: f64 = 0.0125;
pub const LAYERS: usize = 2;
/// The boards' thickness together, m.
pub const SHEATHING: f64 = BOARD * LAYERS as f64;

/// The lining it is built as: free-standing on CW 75 profiles, 2 × 12.5 mm
/// impregnated boards (H2), no wool.
pub const SYSTEM: &str = "3.22.00a d5880bc";

/// The frame's height: it stands inside, under the top board.
const FRAME_HEIGHT: f64 = 1.12;
/// How far it may run to a side of the pan, be deep and high, m.
pub const MAX_SIDE: f64 = 6.0;
pub const MAX_DEPTH: f64 = 1.5;
pub const MAX_HEIGHT: f64 = 6.0;

fn is_false(v: &bool) -> bool {
    !*v
}

/// A pre-wall's size, m, and where it is left open.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PreWall {
    /// From the pan's middle to its end on the left, as one faces it.
    pub left: f64,
    /// And on the right.
    pub right: f64,
    /// From the wall behind to its face, boards included.
    pub depth: f64,
    pub height: f64,
    /// An end against another wall needs no boards.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open_left: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub open_right: bool,
    /// Up to the ceiling: no shelf on top.
    #[serde(default, skip_serializing_if = "is_false")]
    pub open_top: bool,
}

impl Default for PreWall {
    /// The usual one: 600 × 175 × 1200, a 150 mm deep frame and two
    /// boards.
    fn default() -> Self {
        Self {
            left: 0.3,
            right: 0.3,
            depth: jika::PRE_WALL,
            height: 1.2,
            open_left: false,
            open_right: false,
            open_top: false,
        }
    }
}

impl PreWall {
    pub fn width(&self) -> f64 {
        self.left + self.right
    }

    /// Its faces' area, m²: front, ends and shelf, those that are boarded.
    pub fn area(&self) -> f64 {
        let mut a = self.width() * self.height;
        for open in [self.open_left, self.open_right] {
            if !open {
                a += self.depth * self.height;
            }
        }
        if !self.open_top {
            a += self.width() * self.depth;
        }
        a
    }

    /// Within what `pan`'s frame needs and what is allowed.
    pub fn clamped(mut self, pan: Pan) -> Self {
        let side = pan.min_side();
        self.left = self.left.clamp(side, MAX_SIDE);
        self.right = self.right.clamp(side, MAX_SIDE);
        self.depth = self.depth.clamp(pan.min_depth(), MAX_DEPTH);
        self.height = self.height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        self
    }

    fn same(&self, o: &PreWall) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        near(self.left, o.left)
            && near(self.right, o.right)
            && near(self.depth, o.depth)
            && near(self.height, o.height)
            && (self.open_left, self.open_right, self.open_top)
                == (o.open_left, o.open_right, o.open_top)
    }
}

/// The lowest a pre-wall goes, m: its frame under the shelf's boards.
pub const MIN_HEIGHT: f64 = FRAME_HEIGHT + SHEATHING + 0.005;

/// The wall-hung WCs of the catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pan {
    /// No maker's: a frame 500 wide, 120 deep or more.
    Usual,
    /// JIKA Deep on the JIKA Modul WC system: 450 wide, 130 to 165 deep.
    Deep,
}

impl Pan {
    /// The frame's half width and the boards of an end.
    pub fn min_side(self) -> f64 {
        SHEATHING
            + match self {
                Pan::Usual => 0.25,
                Pan::Deep => 0.225,
            }
    }

    pub fn min_depth(self) -> f64 {
        SHEATHING
            + match self {
                Pan::Usual => 0.12,
                Pan::Deep => 0.13,
            }
    }

    /// The WC with the pre-wall `p`, or for a wall drawn by hand.
    pub fn object(self, p: Option<&PreWall>) -> CatalogueObject {
        match self {
            Pan::Usual => fixtures::wc_wall_hung(p),
            Pan::Deep => jika::deep_on_modul(p),
        }
    }
}

/// The wall-hung WC of a catalogue key and whether it comes with its
/// pre-wall.
pub fn of_key(key: &str) -> Option<(Pan, bool)> {
    match key.strip_prefix("starter/").unwrap_or(key) {
        fixtures::WC_PREWALL => Some((Pan::Usual, true)),
        fixtures::WC_HUNG => Some((Pan::Usual, false)),
        jika::WC_PREWALL => Some((Pan::Deep, true)),
        jika::WC_HUNG => Some((Pan::Deep, false)),
        _ => None,
    }
}

/// The wall-hung WC a placed object is, with its pre-wall if it has one.
pub fn of(model: &Model, e: &Element) -> Option<(Pan, Option<PreWall>)> {
    let ElementKind::Object(o) = &e.kind else {
        return None;
    };
    let (pan, with) = of_key(base_type_of(model, e)?.catalogue.as_deref()?)?;
    Some((pan, with.then(|| o.prewall.unwrap_or_default())))
}

/// The WC `e`, one with a pre-wall, its pre-wall made `to`: its shape
/// follows, in its type's materials. None for another object.
pub fn resized(model: &Model, e: &Element, to: PreWall) -> Option<Element> {
    let (pan, now) = of(model, e)?;
    now?;
    let mut out = e.clone();
    dress(&mut out, pan, to, base_type_of(model, e)?);
    Some(out)
}

/// Give the WC `e` of type `base` the pre-wall `to`.
fn dress(e: &mut Element, pan: Pan, to: PreWall, base: &ObjectType) {
    let ElementKind::Object(o) = &mut e.kind else {
        return;
    };
    let to = to.clamped(pan);
    if to.same(&PreWall::default()) {
        (o.prewall, o.own) = (None, None);
        return;
    }
    let mut t = pan.object(Some(&to)).object;
    for p in &mut t.parts {
        p.material = base
            .parts
            .iter()
            .find(|b| b.name == p.name)
            .and_then(|b| b.material);
    }
    t.catalogue = base.catalogue.clone();
    (o.prewall, o.own) = (Some(to), Some(Box::new(t)));
}

/// The change giving the placed wall-hung WC `id` the pre-wall `to`, or
/// taking it off (the WC then hangs on a wall drawn by hand). None for
/// another object or when nothing changes.
pub fn set(model: &Model, id: ElementId, to: Option<PreWall>) -> Option<Transaction> {
    let before = model.get(id)?.clone();
    let (pan, now) = of(model, &before)?;
    if now == to.map(|p| p.clamped(pan)) {
        return None;
    }
    if let (Some(_), Some(p)) = (now, to) {
        let after = resized(model, &before, p)?;
        return Some(Transaction::new("Pre-wall size").replace(before, after));
    }
    let of = |with: bool| pan.object(with.then(PreWall::default).as_ref());
    let c = of(to.is_some());
    let (mut tx, type_id) = crate::objects::add_to_model(model, &c);
    tx.label = if to.is_some() {
        "Add the pre-wall".into()
    } else {
        "Remove the pre-wall".into()
    };
    let mut after = before.clone();
    // a name of its own stays
    if after.name == of(now.is_some()).name {
        after.name = c.name.clone();
    }
    after.of_type = Some(crate::TypeRef::new(type_id));
    if let ElementKind::Object(o) = &mut after.kind {
        (o.prewall, o.own) = (None, None);
    }
    if let Some(p) = to {
        // the type with its materials, as it will stand in the model
        let mut with = model.clone();
        tx.clone().apply(&mut with).ok()?;
        let base = crate::objects::type_of_id(&with, type_id)?.clone();
        dress(&mut after, pan, p, &base);
    }
    Some(tx.replace(before, after))
}

/// A WC's shape without its pre-wall: the fixture itself.
pub fn without(t: &ObjectType) -> ObjectType {
    let mut t = t.clone();
    t.parts.retain(|p| p.name != PART);
    t
}

/// The pre-wall alone, of the shape `e` has.
pub fn parts(model: &Model, e: &Element) -> Vec<crate::objects::ObjectPart> {
    type_of(model, e).map_or(vec![], |t| {
        t.parts.iter().filter(|p| p.name == PART).cloned().collect()
    })
}

/// The lining it is built as.
pub fn system() -> Option<&'static System> {
    drywall::system(SYSTEM).or_else(|| drywall::built_in().iter().find(|s| s.id == SYSTEM))
}

/// What a system's part is, with no maker's name (public procurement).
fn part_name(part: &drywall::Part) -> String {
    let size = |t: &str| {
        t.split_whitespace()
            .find(|w| w.contains('/') || w.contains('x'))
            .unwrap_or("")
            .to_string()
    };
    let mm = |t: &str| {
        let words: Vec<&str> = t.split_whitespace().collect();
        words
            .windows(2)
            .find(|w| w[1] == "mm")
            .map_or(String::new(), |w| format!(" {} mm", w[0]))
    };
    let text = &part.2;
    let own = match part.0.as_str() {
        "profiles_rcw" | "profiles_ruw" => {
            let t = text.replace("Rigiprofil ", "");
            format!("Profil {}", t.split(" - ").next().unwrap_or("").trim())
        }
        "screws" | "screws_2" | "screws_3" | "screws_4" => {
            // 212/25/250: the kind, the length, the pack
            let s = size(text);
            let long = s.split('/').nth(1).unwrap_or("");
            format!("Rýchloskrutky do sadrokartónu dĺžky {long} mm")
        }
        "anchorage" => format!(
            "Natĺkacie hmoždinky {}",
            size(text).split('/').next().unwrap()
        ),
        "connection_seal" => format!("Pripojovacie penové tesnenie{}", mm(text)),
        "putty" => "Škárovací tmel".into(),
        "putty_finish" => "Finálny tmel".into(),
        "tape" => "Výstužná páska škár".into(),
        _ => text.replace("Rigips ", ""),
    };
    own.trim().to_string()
}

/// The pre-walls' lines of the take-off: each one's boards by their area,
/// both layers, and for all of a storey the profiles, screws, tape and
/// compound the lining takes per m² ([`System::parts`]), waste not
/// counted.
pub fn lines(model: &Model) -> Vec<Line> {
    let mut out = vec![];
    // storey → (first WC, m² of lining)
    let mut storeys: Vec<(ElementId, ElementId, f64)> = vec![];
    let line = |element, level, material, thickness, quantity, label| Line {
        element,
        category: "Pre-walls",
        level: Some(level),
        material,
        layer: None,
        thickness,
        quantity,
        perimeter: 0.0,
        label: Some(label),
    };
    for e in model.iter() {
        let (ElementKind::Object(o), Some((_, Some(p)))) = (&e.kind, of(model, e)) else {
            continue;
        };
        let area = p.area();
        out.push(line(
            e.id,
            o.level,
            parts(model, e).first().and_then(|p| p.material),
            BOARD,
            Quantity {
                area: area * LAYERS as f64,
                volume: area * SHEATHING,
                ..Default::default()
            },
            "Sadrokartónová doska impregnovaná (H2) 12,5 mm, 2 vrstvy".to_string(),
        ));
        match storeys.iter_mut().find(|s| s.0 == o.level) {
            Some(s) => s.2 += area,
            None => storeys.push((o.level, e.id, area)),
        }
    }
    let Some(sys) = system() else {
        return out;
    };
    for (level, first, area) in storeys {
        for part in &sys.parts {
            let amount = part.1 * area;
            let mut q = Quantity::default();
            let mut label = part_name(part);
            match part.3.as_str() {
                "ks" => q.count = (amount - 1e-6).ceil().max(0.0) as usize,
                "bm" => q.length = amount,
                // kilograms have no column: in the line's text
                unit => label += &format!(" – {amount:.1} {unit}").replace('.', ","),
            }
            out.push(line(first, level, None, 0.0, q, label));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::{connectors, family_of, ConnKind};
    use glam::DVec2;

    fn placed(key: &str) -> (crate::Document, ElementId) {
        let mut doc = crate::Document::from_model(crate::sample::sample_house());
        let l = doc.model().levels().next().unwrap().0.id;
        let c = crate::catalogue::starter(key).unwrap();
        let (tx, id) = crate::objects::place(doc.model(), &c, l, DVec2::ZERO, 0.0);
        doc.commit(tx).unwrap();
        (doc, id)
    }

    fn bounds(m: &Model, id: ElementId, name: &str) -> (glam::DVec3, glam::DVec3) {
        let mut t = type_of(m, m.get(id).unwrap()).unwrap().clone();
        t.parts.retain(|p| p.name == name);
        t.bounds()
    }

    /// George: the usual pre-wall comes with the WC; wider or deeper to
    /// hide pipes, the pan and its connections move out with the face.
    #[test]
    fn a_wall_hung_wc_has_a_pre_wall_of_any_size() {
        for key in [fixtures::WC_PREWALL, jika::WC_PREWALL] {
            let (mut doc, id) = placed(&format!("starter/{key}"));
            let usual = PreWall::default();
            let e = doc.model().get(id).unwrap();
            assert_eq!(of(doc.model(), e).unwrap().1, Some(usual));
            assert_eq!(
                family_of(doc.model(), e),
                Some("Závesné WC s podomietkovou nádržkou")
            );
            let (lo, hi) = bounds(doc.model(), id, PART);
            assert!((hi - lo - glam::DVec3::new(0.6, 0.175, 1.2)).length() < 1e-9);
            let waste = |m: &Model| {
                connectors(m, m.get(id).unwrap())
                    .into_iter()
                    .find(|c| c.kind == ConnKind::K)
                    .unwrap()
                    .at
            };
            let before = waste(doc.model());
            let pan = bounds(doc.model(), id, "Pan").1.y;
            let to = PreWall {
                left: 0.5,
                right: 1.1,
                depth: 0.3,
                height: 1.5,
                open_right: true,
                ..usual
            };
            let tx = set(doc.model(), id, Some(to)).unwrap();
            doc.commit(tx).unwrap();
            let m = doc.model();
            let (lo, hi) = bounds(m, id, PART);
            assert!((lo - glam::DVec3::new(-0.5, -0.3, 0.0)).length() < 1e-9);
            assert!((hi - glam::DVec3::new(1.1, 0.0, 1.5)).length() < 1e-9);
            assert!((waste(m).y - before.y + 0.125).abs() < 1e-9);
            assert!((bounds(m, id, "Pan").1.y - pan + 0.125).abs() < 1e-9);
            let t = type_of(m, m.get(id).unwrap()).unwrap();
            for p in t.parts.iter().filter(|p| p.name == PART) {
                assert!(p.material.is_some());
            }
            // too narrow or shallow for its frame is not taken
            let tx = set(
                m,
                id,
                Some(PreWall {
                    left: 0.0,
                    depth: 0.05,
                    ..usual
                }),
            )
            .unwrap();
            doc.commit(tx).unwrap();
            let (pan, now) = of(doc.model(), doc.model().get(id).unwrap()).unwrap();
            assert_eq!(now.unwrap().left, pan.min_side());
            assert_eq!(now.unwrap().depth, pan.min_depth());
            // off, on a wall drawn by hand, and on again
            let tx = set(doc.model(), id, None).unwrap();
            doc.commit(tx).unwrap();
            let m = doc.model();
            assert_eq!(of(m, m.get(id).unwrap()).unwrap().1, None);
            assert!(parts(m, m.get(id).unwrap()).is_empty());
            assert!(lines(m).is_empty());
            assert!(bounds(m, id, "Pan").1.y.abs() < 0.05);
            let tx = set(m, id, Some(to)).unwrap();
            doc.commit(tx).unwrap();
            let m = doc.model();
            assert_eq!(of(m, m.get(id).unwrap()).unwrap().1, Some(to));
        }
    }

    /// Its boards, profiles and screws are in the take-off, without a
    /// maker's name; the class of a lining in the data standard.
    #[test]
    fn a_pre_wall_is_taken_off_and_classed() {
        let (mut doc, id) = placed(&format!("starter/{}", fixtures::WC_PREWALL));
        // 0,6 × 1,2 + 2 × 0,175 × 1,2 + 0,6 × 0,175
        let area = 1.245;
        assert!((PreWall::default().area() - area).abs() < 1e-9);
        let all = crate::takeoff::lines(doc.model());
        let ours: Vec<_> = all.iter().filter(|l| l.category == "Pre-walls").collect();
        assert_eq!(ours.len(), 1 + system().unwrap().parts.len());
        assert!((ours[0].quantity.area - 2.0 * area).abs() < 1e-9);
        assert!((ours[0].quantity.volume - 0.025 * area).abs() < 1e-9);
        let find = |s: &str| {
            ours.iter()
                .find(|l| l.label.as_deref().unwrap().starts_with(s))
                .unwrap_or_else(|| panic!("{s}: {ours:?}"))
        };
        assert!((find("Profil CW 75").quantity.length - 1.9 * area).abs() < 1e-9);
        assert!((find("Profil UW 75").quantity.length - 0.8 * area).abs() < 1e-9);
        assert_eq!(find("Natĺkacie hmoždinky 6x60").quantity.count, 3);
        assert_eq!(
            find("Rýchloskrutky do sadrokartónu dĺžky 35 mm")
                .quantity
                .count,
            14
        );
        for l in &ours {
            let t = l.label.as_deref().unwrap();
            assert!(!t.contains("Rig") && !t.contains("Rifi"), "{t}");
        }
        // the ends against walls take no boards
        let open = PreWall {
            open_left: true,
            open_right: true,
            open_top: true,
            ..PreWall::default()
        };
        assert!((open.area() - 0.72).abs() < 1e-9);
        let tx = set(doc.model(), id, Some(open)).unwrap();
        doc.commit(tx).unwrap();
        let m = doc.model();
        assert_eq!(parts(m, m.get(id).unwrap()).len(), 1);

        let phases = [crate::dss::Phase::Permit, crate::dss::Phase::Build];
        let g = crate::dss::prewall(m, &phases, m.get(id).unwrap()).unwrap();
        assert_eq!(g.class.code, "NCB001");
        assert!(g.props.iter().any(|p| p.required));
        for p in g.props.iter().filter(|p| p.required) {
            assert!(p.value.is_some(), "{}", p.prop.name);
        }
        // the WC stays a WC, its size the pan's
        let e = m.get(id).unwrap();
        assert_eq!(crate::dss::auto_class(m, e).unwrap().code, "XKB001");
        let cx = crate::dss::Ctx::new(m);
        let (_, props) = crate::dss::filled(m, &cx, e).unwrap();
        let w = props.iter().find(|p| p.prop.name == "šírka").unwrap();
        let w = w.value.as_ref().unwrap().0.shown(w.prop);
        assert!(w.starts_with("0.36"), "{w}");
    }
}
