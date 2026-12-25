//! Scale a reference (a picture, a PDF or DXF underlay) by two points
//! (George, 2026-11-29): click the base point, which stays where it is,
//! then a second point on the underlay; the underlay then stretches with
//! the pointer, its sides kept in proportion, so that second point lands
//! where the next click is, or as far from the base as the distance
//! typed. Most underlays come with two points whose real distance is
//! known (a dimension on a scan, a parcel side): type it and Enter.
//! While stretching only its outline follows (George, 2026-11-29: the
//! picture itself redrawn every frame was too slow); what it shows is
//! drawn again once, at the click or Enter.

use creabim_core::{Document, Element, ElementId, ElementKind, Transaction};
use glam::DVec2;

/// The undo step's name.
pub const LABEL: &str = "Scale reference by two points";

/// A stretch under way: both points picked, following the pointer.
#[derive(Clone, Debug)]
pub struct RefStretch {
    pub id: ElementId,
    /// The base point: stays where it is.
    pub base: DVec2,
    /// The second point picked on the underlay, where it was.
    pub from: DVec2,
    /// The reference as it was before the stretch.
    pub orig: Element,
    /// The distance from the base point the pointer shows now.
    pub live: Option<f64>,
    /// The real distance typed, if it reads as one: shown instead of
    /// the pointer's.
    pub typed: Option<f64>,
}

impl RefStretch {
    pub fn new(doc: &Document, id: ElementId, base: DVec2, from: DVec2) -> Option<Self> {
        let orig = doc.model().get(id)?.clone();
        matches!(orig.kind, ElementKind::Reference(_)).then_some(RefStretch {
            id,
            base,
            from,
            orig,
            live: None,
            typed: None,
        })
    }

    /// How far apart the two points are before the stretch.
    pub fn picked(&self) -> f64 {
        self.base.distance(self.from)
    }

    /// The reference scaled so the two points are `d` apart, the base
    /// point staying.
    fn scaled(&self, d: f64) -> Result<Element, String> {
        let mut after = self.orig.clone();
        let ElementKind::Reference(r) = &mut after.kind else {
            return Err("It is no longer a reference.".into());
        };
        r.calibrate(self.base, self.from, d)?;
        Ok(after)
    }

    /// Its outline's corners as it would be with the two points `d`
    /// apart: what the view draws while stretching.
    pub fn outline(&self, d: f64) -> Option<[DVec2; 4]> {
        if d < 1e-3 || !d.is_finite() {
            return None;
        }
        match self.scaled(d).ok()?.kind {
            ElementKind::Reference(r) => r.outline(),
            _ => None,
        }
    }

    /// Keep it scaled so the two points are `d` apart, in one undo step;
    /// the status to tell.
    pub fn finish(&mut self, doc: &mut Document, d: f64) -> String {
        if (d - self.picked()).abs() < 1e-9 || d < 1e-3 || !d.is_finite() {
            return "Nothing to scale: the points are where they were.".into();
        }
        let after = match self.scaled(d) {
            Ok(a) => a,
            Err(why) => return why,
        };
        let Some(current) = doc.model().get(self.id).cloned() else {
            return "The reference is gone.".into();
        };
        match doc.commit(Transaction::new(LABEL).replace(current, after)) {
            Ok(()) => {
                let k = d / self.picked().max(1e-9);
                format!(
                    "Scaled by two points: they are {} apart now (× {k:.4}).",
                    crate::units::len(d)
                )
            }
            Err(e) => e.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use creabim_core::reference::{RefSource, Reference};

    fn picture(doc: &mut Document) -> ElementId {
        let mut r = Reference::new(
            RefSource::Image {
                path: "scan.png".into(),
                width: 10.0,
                dpi: None,
            },
            vec![],
        );
        r.at = DVec2::new(5.0, 5.0);
        r.rotation = 30.0;
        r.bounds = Some([DVec2::ZERO, DVec2::new(10.0, 10.0)]);
        let e = Element::new("Picture", ElementKind::Reference(r));
        let id = e.id;
        doc.commit(Transaction::new("Add").insert(e)).unwrap();
        id
    }

    fn reference(doc: &Document, id: ElementId) -> Reference {
        match &doc.model().get(id).unwrap().kind {
            ElementKind::Reference(r) => r.clone(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn base_stays_second_point_lands_at_the_distance() {
        let mut doc = Document::default();
        let id = picture(&mut doc);
        let (base, from) = (DVec2::new(1.0, 1.0), DVec2::new(4.0, 1.0));
        let mut s = RefStretch::new(&doc, id, base, from).unwrap();
        // the pointer moves (only the outline follows), then 6 m is typed
        let before = reference(&doc, id);
        let o = s.outline(4.5).unwrap();
        assert!((o[1].distance(o[0]) - 10.0 * 1.5).abs() < 1e-9);
        assert_eq!(
            reference(&doc, id),
            before,
            "nothing redrawn while stretching"
        );
        s.finish(&mut doc, 6.0);
        let r = reference(&doc, id);
        let orig = match &s.orig.kind {
            ElementKind::Reference(r) => r.clone(),
            _ => unreachable!(),
        };
        // where the picked points are in the picture's own coordinates
        let (b0, f0) = (orig.unplace(base), orig.unplace(from));
        assert!((r.place(b0) - base).length() < 1e-9, "the base point stays");
        assert!((r.place(f0).distance(base) - 6.0).abs() < 1e-9);
        assert!((r.scale - 2.0).abs() < 1e-9, "sides kept in proportion");
        // one undo step takes it all back
        assert!(doc.undo());
        assert_eq!(reference(&doc, id), orig);
    }
}
