//! Scale a reference (a picture, a PDF or DXF underlay) by two points
//! (George, 2026-11-29): click the base point, which stays where it is,
//! then a second point on the underlay; the underlay then stretches with
//! the pointer, its sides kept in proportion, so that second point lands
//! where the next click is, or as far from the base as the distance
//! typed. Most underlays come with two points whose real distance is
//! known (a dimension on a scan, a parcel side): type it and Enter.

use creabim_core::{Document, Element, ElementId, ElementKind, Transaction};
use glam::DVec2;

/// The undo step's name: one step, however long the stretching.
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
    /// The preview is in the model (one undo step).
    pub shown: bool,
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
            shown: false,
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

    /// Show it scaled so the two points are `d` apart (a live preview,
    /// one undo step however often it changes).
    pub fn preview(&mut self, doc: &mut Document, d: f64) -> Result<(), String> {
        if d < 1e-3 || !d.is_finite() {
            return Ok(());
        }
        let after = self.scaled(d)?;
        let Some(current) = doc.model().get(self.id).cloned() else {
            return Err("The reference is gone.".into());
        };
        if current == after {
            return Ok(());
        }
        let tx = Transaction::new(LABEL).replace(current, after);
        // the first frame starts a step of its own: never folded into an
        // earlier stretch of the same name
        let done = if self.shown && doc.undo_label() == Some(LABEL) {
            doc.commit_merged(tx)
        } else {
            doc.commit(tx)
        };
        done.map_err(|e| e.to_string())?;
        self.shown = true;
        Ok(())
    }

    /// Put it back as it was: the preview leaves no undo step.
    pub fn cancel(&mut self, doc: &mut Document) {
        if self.shown && doc.undo_label() == Some(LABEL) {
            doc.discard_last();
        }
        self.shown = false;
    }

    /// Keep it scaled so the two points are `d` apart; the status to tell.
    pub fn finish(&mut self, doc: &mut Document, d: f64) -> String {
        if (d - self.picked()).abs() < 1e-9 {
            self.cancel(doc);
            return "Nothing to scale: the points are where they were.".into();
        }
        match self.preview(doc, d) {
            Ok(()) if self.shown => {
                let k = d / self.picked().max(1e-9);
                format!(
                    "Scaled by two points: they are {} apart now (× {k:.4}).",
                    crate::units::len(d)
                )
            }
            Ok(()) => "Nothing to scale: the points are where they were.".into(),
            Err(why) => why,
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
        // the pointer moves, then 6 m is typed
        s.preview(&mut doc, 4.5).unwrap();
        s.preview(&mut doc, 5.0).unwrap();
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

    #[test]
    fn cancel_leaves_no_trace() {
        let mut doc = Document::default();
        let id = picture(&mut doc);
        let before = reference(&doc, id);
        let mut s = RefStretch::new(&doc, id, DVec2::ZERO, DVec2::X).unwrap();
        s.preview(&mut doc, 3.0).unwrap();
        s.cancel(&mut doc);
        assert_eq!(reference(&doc, id), before);
        assert_eq!(doc.undo_label(), Some("Add"));
    }
}
