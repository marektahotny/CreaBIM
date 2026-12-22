//! Detaching a derived element from what shapes it, and following it
//! again (George 2026-12-21).
//!
//! A railing along a stair, a profile swept along a wall, the insulation
//! and render round a column or beam, a dormer's walls and roof, a
//! soffit under an overhang and a downpipe's way down the facade are made and kept by the program. Detached, an element stays exactly where
//! it is, with the same sizes, and is edited like any other by its grips
//! and in Properties; a change of the stair, wall, column or main roof no
//! longer reshapes it. It keeps its level, so it moves with its storey.
//! What it followed is remembered, so it can follow it again.
//!
//! Each kind keeps its own mark: [`Railing::was`], [`Part::was`],
//! [`WrapPiece::own`](crate::wrap::WrapPiece::own),
//! [`Dormer::own`](crate::dormer::Dormer::own),
//! [`Truss::own`](crate::truss::Truss::own), [`Pipe::fits`](crate::mep::Pipe::fits),
//! [`Soffit::own`](crate::soffit::Soffit::own) and
//! [`Downpipe::route`](crate::flashing::Downpipe::route).

use crate::flashing::FlashingItem;
use crate::members::Railing;
use crate::parts::{Form, Part, Path};
use crate::{Element, ElementId, ElementKind, Model, Transaction};
use glam::DVec3;

/// What a derived element follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bond {
    /// A railing: a stair's side.
    Stair,
    /// A swept profile: a wall.
    Wall,
    /// A board of insulation or render: a column or beam.
    Member,
    /// A dormer: the main roof and the dormer's own sizes.
    Dormer,
    /// A downpipe: the facade under its gutter, which it hangs from still
    /// once it goes its own way.
    Facade,
    /// A pipe whose fittings were chosen by hand: how the pipes run (the
    /// element is the pipe itself).
    Run,
    /// A soffit: the roof's overhang and its trusses.
    Overhang,
    /// A roof truss: its members laid out under the roof (the element is
    /// the truss itself).
    Members,
}

/// What `e` follows, and the element it is.
pub fn bond(e: &Element) -> Option<(Bond, ElementId)> {
    match &e.kind {
        ElementKind::Railing(r) => r.stair.map(|s| (Bond::Stair, s.stair)),
        ElementKind::Part(p) => p.host().map(|w| (Bond::Wall, w)),
        ElementKind::Dormer(d) if d.own.is_none() => Some((Bond::Dormer, d.roof)),
        ElementKind::Soffit(s) if s.own.is_none() => Some((Bond::Overhang, s.roof)),
        ElementKind::Flashing(_) => crate::downroute::downpipe(e)
            .filter(|d| d.route.is_none())
            .map(|d| (Bond::Facade, d.gutter)),
        ElementKind::Beam(_) if crate::truss::is_truss(e) => crate::truss::of(e)
            .filter(|t| t.own.is_none())
            .map(|_| (Bond::Members, e.id)),
        _ => crate::wrap::piece_of(e)?
            .follows()
            .map(|h| (Bond::Member, h)),
    }
}

/// What `e`, detached, followed. The element may be gone.
pub fn detached(e: &Element) -> Option<(Bond, ElementId)> {
    match &e.kind {
        ElementKind::Railing(r) => r.was.map(|s| (Bond::Stair, s.stair)),
        ElementKind::Part(p) => match &p.was {
            Some(Path::Wall { wall, .. }) => Some((Bond::Wall, *wall)),
            _ => None,
        },
        ElementKind::Dormer(d) => d.own.as_ref().map(|_| (Bond::Dormer, d.roof)),
        ElementKind::Soffit(s) => s.own.as_ref().map(|_| (Bond::Overhang, s.roof)),
        ElementKind::Pipe(p) if !p.fits.is_empty() => Some((Bond::Run, e.id)),
        ElementKind::Flashing(_) => crate::downroute::downpipe(e)
            .filter(|d| d.route.is_some())
            .map(|d| (Bond::Facade, d.gutter)),
        ElementKind::Beam(_) if crate::truss::is_truss(e) => crate::truss::of(e)
            .filter(|t| t.own.is_some())
            .map(|_| (Bond::Members, e.id)),
        _ => {
            let p = crate::wrap::piece_of(e)?;
            p.own.then_some((Bond::Member, p.host))
        }
    }
}

/// The boards round column or beam `host`: those following it, or those
/// detached.
pub fn boards(model: &Model, host: ElementId, own: bool) -> Vec<ElementId> {
    model
        .iter()
        .filter(|e| crate::wrap::piece_of(e).is_some_and(|p| p.host == host && p.own == own))
        .map(|e| e.id)
        .collect()
}

/// `ids` detached, in one step. Those that follow nothing are passed over.
pub fn detach(model: &Model, ids: &[ElementId]) -> Result<Transaction, String> {
    each(model, ids, "Detach", |e| {
        bond(e).is_some().then(|| freed(model, e))
    })
}

/// `ids`, detached before, following what they did, in one step.
pub fn rejoin(model: &Model, ids: &[ElementId]) -> Result<Transaction, String> {
    each(model, ids, "Follow again", |e| {
        detached(e).is_some().then(|| bound(model, e))
    })
}

fn each(
    model: &Model,
    ids: &[ElementId],
    label: &str,
    change: impl Fn(&Element) -> Option<Result<ElementKind, String>>,
) -> Result<Transaction, String> {
    let mut tx = Transaction::new(label);
    for e in ids.iter().filter_map(|id| model.get(*id)) {
        if let Some(kind) = change(e) {
            let mut after = e.clone();
            after.kind = kind?;
            tx = tx.replace(e.clone(), after);
        }
    }
    Ok(tx)
}

/// `e` detached.
fn freed(model: &Model, e: &Element) -> Result<ElementKind, String> {
    let mut kind = e.kind.clone();
    match &mut kind {
        ElementKind::Railing(r) => {
            r.path = above(model, r.level, r.path_in(model));
            if r.path.len() < 2 {
                return Err("The railing has no path to keep".into());
            }
            r.was = r.stair.take();
        }
        ElementKind::Part(p) => {
            let (points, closed) = p.path(model).ok_or("The profile has no path to keep")?;
            let points = above(model, p.level, points);
            if let Form::Sweep { path, .. } = &mut p.form {
                p.was = Some(std::mem::replace(
                    path,
                    Path::Points {
                        points,
                        closed,
                        normal: None,
                    },
                ));
            }
        }
        ElementKind::Dormer(d) => {
            let hole = crate::dormer::hole(model, d).ok_or("The dormer has no shape to keep")?;
            d.own = Some(hole);
        }
        ElementKind::Soffit(s) => s.free(model)?,
        ElementKind::Flashing(f) => {
            if let FlashingItem::Downpipe(d) = &mut f.item {
                crate::downroute::free(model, d);
            }
        }
        ElementKind::Column(c) => c.piece.iter_mut().for_each(|p| p.own = true),
        ElementKind::Beam(b) => match b.framing.as_mut().and_then(|f| f.truss.as_mut()) {
            Some(t) if crate::truss::is_truss(e) => {
                let own = crate::truss::own_members(model, e)
                    .ok_or("The truss has no members to keep: there is no roof over it")?;
                t.own = Some(own);
            }
            _ => b.piece.iter_mut().for_each(|p| p.own = true),
        },
        _ => {}
    }
    Ok(kind)
}

/// `e` following again what it did.
fn bound(model: &Model, e: &Element) -> Result<ElementKind, String> {
    let mut kind = e.kind.clone();
    match &mut kind {
        ElementKind::Railing(r) => rejoin_railing(model, r)?,
        ElementKind::Part(p) => rejoin_part(model, p)?,
        ElementKind::Dormer(d) => {
            d.own = None;
            if let Some(why) = crate::dormer::check(model, d).into_iter().next() {
                return Err(why);
            }
        }
        ElementKind::Soffit(s) => s.follow(model)?,
        ElementKind::Pipe(p) => p.fits.clear(),
        ElementKind::Flashing(f) => {
            if let FlashingItem::Downpipe(d) = &mut f.item {
                crate::downroute::follow(model, d);
            }
        }
        ElementKind::Column(c) => {
            if let Some(p) = &mut c.piece {
                p.own = false;
                wrapped(model, *p)?;
            }
        }
        ElementKind::Beam(b) => {
            if let Some(t) = b.framing.as_mut().and_then(|f| f.truss.as_mut()) {
                t.own = None;
            }
            if let Some(p) = &mut b.piece {
                p.own = false;
                wrapped(model, *p)?;
            }
        }
        _ => {}
    }
    Ok(kind)
}

fn rejoin_railing(model: &Model, r: &mut Railing) -> Result<(), String> {
    let Some(side) = r.was else { return Ok(()) };
    let Some(ElementKind::Stair(s)) = model.get(side.stair).map(|e| &e.kind) else {
        return Err("The stair it followed is gone".into());
    };
    r.level = s.level;
    r.path.clear();
    r.stair = r.was.take();
    Ok(())
}

fn rejoin_part(model: &Model, p: &mut Part) -> Result<(), String> {
    let Some(Path::Wall { wall, .. }) = &p.was else {
        return Ok(());
    };
    if !matches!(
        model.get(*wall).map(|e| &e.kind),
        Some(ElementKind::Wall(_))
    ) {
        return Err("The wall it followed is gone".into());
    }
    if let (Form::Sweep { path, .. }, Some(was)) = (&mut p.form, p.was.take()) {
        *path = was;
    }
    Ok(())
}

/// Does the element board `p` followed still have insulation or render on
/// that side? Without it the board would be taken away.
fn wrapped(model: &Model, p: crate::wrap::WrapPiece) -> Result<(), String> {
    let on = |q: Option<crate::wrap::WrapPiece>| q == Some(p);
    let has = match model.get(p.host).map(|e| &e.kind) {
        Some(ElementKind::Column(c)) => crate::wrap::column_boards(p.host, c)
            .iter()
            .any(|c| on(c.piece)),
        Some(ElementKind::Beam(b)) => crate::wrap::beam_boards(p.host, b)
            .iter()
            .any(|b| on(b.piece)),
        _ => return Err("The column or beam it followed is gone".into()),
    };
    if has {
        Ok(())
    } else {
        Err("The column or beam has no insulation or render on that side any more".into())
    }
}

/// Points in model coordinates with their heights above `level`.
fn above(model: &Model, level: ElementId, points: Vec<DVec3>) -> Vec<DVec3> {
    let z = crate::members::elevation(model, level);
    points.into_iter().map(|p| p - DVec3::Z * z).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::WallEdge;
    use crate::wrap::Wrap;
    use crate::{Beam, Column, Document, Level, Profile, Stair, Wall};
    use glam::DVec2;

    fn doc() -> (Document, ElementId) {
        let mut doc = Document::new();
        let level = Element::new(
            "1.NP",
            ElementKind::Level(Level {
                elevation: 0.5,
                height: 3.0,
            }),
        );
        let id = level.id;
        doc.commit(Transaction::new("level").insert(level)).unwrap();
        (doc, id)
    }

    fn add(doc: &mut Document, name: &str, kind: ElementKind) -> ElementId {
        let e = Element::new(name, kind);
        let id = e.id;
        doc.commit(Transaction::new("add").insert(e)).unwrap();
        id
    }

    fn edit(doc: &mut Document, id: ElementId, f: impl FnOnce(&mut ElementKind)) {
        let before = doc.model().get(id).unwrap().clone();
        let mut after = before.clone();
        f(&mut after.kind);
        doc.commit(Transaction::new("edit").replace(before, after))
            .unwrap();
    }

    fn free(doc: &mut Document, ids: &[ElementId]) {
        let tx = detach(doc.model(), ids).unwrap();
        doc.commit(tx).unwrap();
    }

    fn railing(doc: &Document, id: ElementId) -> Railing {
        match &doc.model().get(id).unwrap().kind {
            ElementKind::Railing(r) => r.clone(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_railing_leaves_its_stair_and_follows_it_again() {
        let (mut doc, level) = doc();
        let stair = add(
            &mut doc,
            "Schodisko",
            ElementKind::Stair(Stair::new(level, DVec2::ZERO, 0.0)),
        );
        for (fixing, wall) in [
            (crate::members::Fixing::Top, None),
            (crate::members::Fixing::Side, None),
            (
                crate::members::Fixing::Top,
                Some(crate::members::WallRail {
                    left: true,
                    clear: 0.05,
                    spacing: 1.0,
                }),
            ),
        ] {
            let mut r = Railing::along_stair(doc.model(), stair, true).unwrap();
            (r.fixing, r.wall) = (fixing, wall);
            let id = add(&mut doc, "Zábradlie", ElementKind::Railing(r));
            let before = railing(&doc, id);
            let (axis, out) = (
                before.axis(doc.model()),
                before.outward(doc.model(), &before.path_in(doc.model())),
            );
            free(&mut doc, &[id]);
            let own = railing(&doc, id);
            assert_eq!(own.stair, None);
            // exactly where it was, looking out the same way
            let near = |a: &[DVec3], b: &[DVec3]| {
                a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.distance(*b) < 1e-9)
            };
            assert!(near(&own.axis(doc.model()), &axis));
            assert_eq!(own.outward(doc.model(), &own.path_in(doc.model())), out);
            // the stair moves, the railing stays
            edit(&mut doc, stair, |k| {
                if let ElementKind::Stair(s) = k {
                    s.start.x += 2.0;
                }
            });
            assert!(near(&railing(&doc, id).axis(doc.model()), &axis));
            assert_eq!(
                detached(doc.model().get(id).unwrap()),
                Some((Bond::Stair, stair))
            );
            // it follows again: beside the stair where that is now
            let tx = rejoin(doc.model(), &[id]).unwrap();
            doc.commit(tx).unwrap();
            assert_eq!(railing(&doc, id), before);
            let moved = railing(&doc, id).axis(doc.model());
            assert!((moved[0].x - axis[0].x - 2.0).abs() < 1e-9);
            edit(&mut doc, stair, |k| {
                if let ElementKind::Stair(s) = k {
                    s.start.x -= 2.0;
                }
            });
        }
    }

    #[test]
    fn a_detached_railing_outlives_its_stair_and_moves_with_its_storey() {
        let (mut doc, level) = doc();
        let stair = add(
            &mut doc,
            "Schodisko",
            ElementKind::Stair(Stair::new(level, DVec2::ZERO, 0.0)),
        );
        let r = Railing::along_stair(doc.model(), stair, false).unwrap();
        let id = add(&mut doc, "Zábradlie", ElementKind::Railing(r));
        free(&mut doc, &[id]);
        let axis = railing(&doc, id).axis(doc.model());
        let tx = Transaction::new("del").remove_cascade(doc.model(), stair);
        doc.commit(tx).unwrap();
        assert!(doc.model().get(id).is_some());
        assert_eq!(
            rejoin(doc.model(), &[id]).unwrap_err(),
            "The stair it followed is gone"
        );
        edit(&mut doc, level, |k| {
            if let ElementKind::Level(l) = k {
                l.elevation += 0.3;
            }
        });
        let up = railing(&doc, id).axis(doc.model());
        assert!((up[0].z - axis[0].z - 0.3).abs() < 1e-9);
    }

    #[test]
    fn a_profile_leaves_its_wall_and_follows_it_again() {
        let (mut doc, level) = doc();
        let wall = add(
            &mut doc,
            "Stena",
            ElementKind::Wall(Wall::new(
                level,
                DVec2::ZERO,
                DVec2::new(5.0, 0.0),
                0.3,
                2.8,
            )),
        );
        let part = Part::sweep(
            level,
            crate::parts::coping(0.3, 0.03, 0.06),
            Path::Wall {
                wall,
                edge: WallEdge::Top,
                offset: 0.1,
                extend: [0.2, 0.0],
            },
        );
        let id = add(&mut doc, "Rímsa", ElementKind::Part(part.clone()));
        let path = |doc: &Document| match &doc.model().get(id).unwrap().kind {
            ElementKind::Part(p) => p.path(doc.model()).unwrap(),
            _ => unreachable!(),
        };
        let was = path(&doc);
        free(&mut doc, &[id]);
        assert_eq!(path(&doc), was);
        edit(&mut doc, wall, |k| {
            if let ElementKind::Wall(w) = k {
                w.height = 2.0;
            }
        });
        assert_eq!(path(&doc), was);
        // left out of a view without walls, as it was on its wall
        let no_walls = crate::visibility::ViewHidden {
            categories: vec![crate::visibility::Category::Walls],
            ..Default::default()
        };
        assert!(no_walls.hidden_set(doc.model()).contains(&id));
        let tx = rejoin(doc.model(), &[id]).unwrap();
        doc.commit(tx).unwrap();
        assert_eq!(
            doc.model().get(id).unwrap().kind,
            ElementKind::Part(part.clone())
        );
        assert!((path(&doc).0[0].z - 2.6).abs() < 1e-9);
        // detached, it stays when its wall is deleted
        free(&mut doc, &[id]);
        let tx = Transaction::new("del").remove_cascade(doc.model(), wall);
        doc.commit(tx).unwrap();
        assert_eq!(path(&doc).0[0].z, 2.6);
        assert!(rejoin(doc.model(), &[id]).is_err());
    }

    #[test]
    fn insulation_leaves_its_column_and_follows_it_again() {
        let (mut doc, level) = doc();
        let square = Profile::Rectangle {
            width: 0.3,
            depth: 0.3,
        };
        let mut c = Column::new(level, DVec2::ZERO, square);
        c.wrap = Some(Wrap {
            insulation: None,
            sides: [0.1, 0.0, 0.1, 0.0],
            plaster: None,
            plaster_thickness: 0.0,
            formwork: None,
        });
        let host = add(&mut doc, "Stĺp", ElementKind::Column(c));
        let all = boards(doc.model(), host, false);
        assert_eq!(all.len(), 2);
        let at = |doc: &Document, id| match &doc.model().get(id).unwrap().kind {
            ElementKind::Column(c) => c.position,
            _ => unreachable!(),
        };
        let was = at(&doc, all[0]);
        free(&mut doc, &all[..1]);
        edit(&mut doc, host, |k| {
            if let ElementKind::Column(c) = k {
                c.position.x += 1.0;
            }
        });
        // one stays, the other goes with the column; none is made anew
        assert_eq!(at(&doc, all[0]), was);
        assert_eq!(boards(doc.model(), host, false), vec![all[1]]);
        assert_eq!(boards(doc.model(), host, true), vec![all[0]]);
        // moved by hand it keeps the change
        edit(&mut doc, all[0], |k| {
            if let ElementKind::Column(c) = k {
                c.position.y = -0.7;
            }
        });
        assert_eq!(at(&doc, all[0]).y, -0.7);
        assert_eq!(crate::checks::hand_edited(doc.model()).len(), 1);
        let tx = rejoin(doc.model(), &all).unwrap();
        doc.commit(tx).unwrap();
        assert!((at(&doc, all[0]) - was - DVec2::X).length() < 1e-9);
        assert_eq!(boards(doc.model(), host, false).len(), 2);
        // no board on that side any more: it doesn't vanish, it says why
        free(&mut doc, &all);
        edit(&mut doc, host, |k| {
            if let ElementKind::Column(c) = k {
                c.wrap = None;
            }
        });
        assert_eq!(boards(doc.model(), host, true).len(), 2);
        assert!(rejoin(doc.model(), &all).is_err());
        // and it outlives the column
        let tx = Transaction::new("del").remove_cascade(doc.model(), host);
        doc.commit(tx).unwrap();
        assert!(all.iter().all(|id| doc.model().get(*id).is_some()));
    }

    #[test]
    fn a_beams_insulation_detaches_as_a_columns() {
        let (mut doc, level) = doc();
        let mut b = Beam::new(level, DVec2::ZERO, DVec2::new(4.0, 0.0));
        b.wrap = Some(Wrap {
            insulation: None,
            sides: [0.08, 0.08, 0.0, 0.0],
            plaster: None,
            plaster_thickness: 0.0,
            formwork: None,
        });
        let host = add(&mut doc, "Trám", ElementKind::Beam(b));
        let all = boards(doc.model(), host, false);
        assert_eq!(all.len(), 2);
        let kinds: Vec<_> = all
            .iter()
            .map(|id| doc.model().get(*id).unwrap().clone())
            .collect();
        free(&mut doc, &all);
        edit(&mut doc, host, |k| {
            if let ElementKind::Beam(b) = k {
                b.end.x = 6.0;
            }
        });
        for e in &kinds {
            let (ElementKind::Beam(a), ElementKind::Beam(b)) =
                (&e.kind, &doc.model().get(e.id).unwrap().kind)
            else {
                unreachable!()
            };
            assert_eq!((a.start, a.end), (b.start, b.end));
        }
        doc.undo();
        doc.undo();
        assert_eq!(boards(doc.model(), host, false).len(), 2);
    }
}
