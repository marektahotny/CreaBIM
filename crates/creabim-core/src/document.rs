use crate::{Element, ElementId, Model, ModelError, Transaction};
use std::sync::atomic::{AtomicU64, Ordering};

/// What an edit brings with it that the core cannot work out itself: the
/// app sets it once (the underfloor heating's pipes and valves laid by
/// its design, kept in step with every edit; see `creabim_geom`). It
/// returns the ops to add to the edit, none when nothing changes.
pub type Settler = fn(&Model, &Transaction) -> Transaction;

static SETTLER: std::sync::OnceLock<Settler> = std::sync::OnceLock::new();

/// Set the [`Settler`] every edit runs last (once; later calls are
/// ignored).
pub fn set_settler(f: Settler) {
    let _ = SETTLER.set(f);
}

/// Identity of one undo step's content. A new id is issued whenever a step is
/// committed or amended, so a persistence layer can tell which steps changed
/// since it last looked by comparing ids instead of whole transactions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StepId(u64);

impl StepId {
    /// Ids are unique across every document in the process, so a store
    /// mirroring one document never confuses its steps with another's.
    fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        StepId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// One entry of the undo or redo stack.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub id: StepId,
    pub tx: Transaction,
}

impl Step {
    fn new(tx: Transaction) -> Self {
        Self {
            id: StepId::next(),
            tx,
        }
    }
}

/// A model plus its edit history. All edits go through [`Document::commit`].
#[derive(Debug, Default)]
pub struct Document {
    model: Model,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// An element whose parameters new elements of its kind take (Alt+click
    /// picks one up; see [`crate::pickup`]).
    pickup: Option<Element>,
    /// The renovation state elements drawn now take (see
    /// [`Document::set_new_reno`]); none leaves them new.
    new_reno: Option<crate::reno::Reno>,
}

impl Document {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_model(model: Model) -> Self {
        Self {
            model,
            ..Self::default()
        }
    }

    /// Rebuild a document with its history, e.g. when loading a saved project.
    /// `undo` and `redo` are ordered like the live stacks: the next step to
    /// undo (or redo) is last. Every step is replayed on a scratch copy of the
    /// model first, so a damaged history is reported here rather than making a
    /// later [`Document::undo`] panic.
    pub fn from_parts(
        model: Model,
        undo: Vec<Transaction>,
        redo: Vec<Transaction>,
    ) -> Result<Self, ModelError> {
        let mut scratch = model.clone();
        for tx in undo.iter().rev() {
            tx.inverse().apply(&mut scratch)?;
        }
        for tx in undo.iter().chain(redo.iter().rev()) {
            tx.apply(&mut scratch)?;
        }
        Ok(Self {
            model,
            undo: undo.into_iter().map(Step::new).collect(),
            redo: redo.into_iter().map(Step::new).collect(),
            pickup: None,
            new_reno: None,
        })
    }

    /// Like [`Document::from_parts`], but a history that doesn't fit the
    /// model is cut rather than refused: the model is what the project is,
    /// the history only how it got there. The undo steps kept are the
    /// newest ones that still unwind cleanly; the redo steps go when they
    /// don't fit. Returns how many undo and redo steps were dropped.
    pub fn from_parts_mended(
        model: Model,
        undo: Vec<Transaction>,
        redo: Vec<Transaction>,
    ) -> (Self, usize, usize) {
        if let Ok(doc) = Self::from_parts(model.clone(), undo.clone(), redo.clone()) {
            return (doc, 0, 0);
        }
        // how far back the newest steps unwind (a step applies all or
        // nothing, so the scratch copy stays whole where it stops)
        let mut scratch = model.clone();
        let mut keep_from = undo.len();
        while keep_from > 0 && undo[keep_from - 1].inverse().apply(&mut scratch).is_ok() {
            keep_from -= 1;
        }
        let (n_undo, n_redo) = (undo.len(), redo.len());
        let kept: Vec<Transaction> = undo.into_iter().skip(keep_from).collect();
        if let Ok(doc) = Self::from_parts(model.clone(), kept.clone(), redo) {
            return (doc, keep_from, 0);
        }
        if let Ok(doc) = Self::from_parts(model.clone(), kept, vec![]) {
            return (doc, keep_from, n_redo);
        }
        (Self::from_model(model), n_undo, n_redo)
    }

    /// Take the document apart into what [`Document::from_parts`] accepts.
    pub fn into_parts(self) -> (Model, Vec<Transaction>, Vec<Transaction>) {
        let txs = |v: Vec<Step>| v.into_iter().map(|s| s.tx).collect();
        (self.model, txs(self.undo), txs(self.redo))
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    /// The undo stack, oldest first; the next step to undo is last.
    pub fn undo_steps(&self) -> &[Step] {
        &self.undo
    }

    /// The redo stack; the next step to redo is last.
    pub fn redo_steps(&self) -> &[Step] {
        &self.redo
    }

    /// New elements of the kind of `template` take its parameters until
    /// it is set to none (see [`crate::pickup`]).
    pub fn set_pickup(&mut self, template: Option<Element>) {
        self.pickup = template;
    }

    pub fn pickup(&self) -> Option<&Element> {
        self.pickup.as_ref()
    }

    /// What drawing in a view of a renovation stage makes new elements: in
    /// an existing-state or demolition view they are existing, so they
    /// show there (a wall drawn in such a plan vanished as it was drawn,
    /// George 2026-12-02); elsewhere they stay new.
    pub fn set_new_reno(&mut self, view: Option<crate::reno::RenoView>) {
        use crate::reno::{Reno, RenoView};
        self.new_reno = match view {
            Some(RenoView::Existing | RenoView::Demolition) => Some(Reno::Existing),
            _ => None,
        };
    }

    pub fn commit(&mut self, tx: Transaction) -> Result<(), ModelError> {
        if tx.ops.is_empty() {
            return Ok(());
        }
        let mut tx = tx;
        if let Some(t) = &self.pickup {
            for op in &mut tx.ops {
                if let crate::Op::Insert(e) = op {
                    crate::pickup::adopt(&self.model, t, e);
                }
            }
        }
        if let Some(r) = self.new_reno {
            for op in &mut tx.ops {
                if let crate::Op::Insert(e) = op {
                    if e.reno.is_none() && crate::reno::has_state(&e.kind) {
                        e.reno = Some(r);
                    }
                }
            }
        }
        self.apply_settled(&mut tx)?;
        self.undo.push(Step::new(tx));
        self.redo.clear();
        Ok(())
    }

    /// Apply `tx`, then what keeps walls in place around it (location
    /// lines, heights tied to levels; see [`crate::walls`]), added to `tx`
    /// so it all undoes as one step.
    fn apply_settled(&mut self, tx: &mut Transaction) -> Result<(), ModelError> {
        let locked = crate::lock::before(&self.model);
        self.apply_settled_free(tx)?;
        // nothing moves what is locked (crate::lock): the whole edit goes
        if let Some(id) = crate::lock::moved(&self.model, &locked) {
            tx.inverse()
                .apply(&mut self.model)
                .expect("an edit just applied undoes");
            return Err(ModelError::Locked(id));
        }
        Ok(())
    }

    fn apply_settled_free(&mut self, tx: &mut Transaction) -> Result<(), ModelError> {
        let kept = crate::walls::lines_kept(&self.model, tx);
        tx.apply(&mut self.model)?;
        // a road's area follows its axis (crate::road)
        let extra = crate::road::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // a dormer's walls and roof follow it, its roof and its parts
        // (first: the walls it makes are then joined like any other)
        let extra = crate::dormer::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        let levels = crate::walls::touches_walls(tx);
        if !kept.is_empty() || levels {
            let extra = crate::walls::settle(&self.model, &kept, levels);
            if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
                tx.ops.extend(extra.ops);
            }
        }
        // a joined wall end sits exactly on the wall it joins (George
        // 2026-12-12): the walls edited and those joined to them
        if levels {
            let touched: std::collections::HashSet<ElementId> = tx
                .ops
                .iter()
                .filter_map(|op| match op {
                    crate::Op::Insert(e) | crate::Op::Replace { after: e, .. }
                        if matches!(e.kind, crate::ElementKind::Wall(_)) =>
                    {
                        Some(e.id)
                    }
                    _ => None,
                })
                .collect();
            if !touched.is_empty() {
                let extra = crate::joins::ends_onto_joins(&self.model, Some(&touched));
                if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
                    tx.ops.extend(extra.ops);
                }
            }
        }
        // instances mark what they now set for themselves (see crate::types)
        if crate::types::touches_instances(tx) {
            let extra = crate::types::settle(&self.model, tx);
            if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
                tx.ops.extend(extra.ops);
            }
        }
        // what came down from the map moves as one, S-JTSK with it
        let extra = crate::mapgroup::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // a wall's own outline and its height go together
        let extra = crate::wallshape::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // doors and windows stay at their height over the floor when
        // their wall's base is sunk or raised
        let extra = crate::walls::keep_openings(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // system lintels follow their doors and windows
        let extra = crate::masonry::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // insulation and render follow the columns and beams they wrap
        let extra = crate::wrap::settle(&self.model);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // downpipes sized by their gutters follow them
        let extra = crate::flashing::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // trusses stop short of a soffit at their ends (and run back out
        // to the eave where it went)
        let extra = crate::soffit::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // held dimensions move the other end of what moved (the padlock)
        for round in crate::holds::settle(&self.model, tx) {
            if round.apply(&mut self.model).is_ok() {
                tx.ops.extend(round.ops);
            }
        }
        // the bodies of free forms stay with their elements
        let extra = crate::freeform::settle(&self.model, tx);
        if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
            tx.ops.extend(extra.ops);
        }
        // the reinforcement details keep their positions' marks, a deleted
        // reinforcement drawing leaves no list of reinforcement behind
        if let Some(extra) = crate::structural::settle_views(&self.model, tx) {
            if extra.apply(&mut self.model).is_ok() {
                tx.ops.extend(extra.ops);
            }
        }
        // what the app keeps in step (the underfloor heating's pipes)
        if let Some(f) = SETTLER.get() {
            let extra = f(&self.model, tx);
            if !extra.ops.is_empty() && extra.apply(&mut self.model).is_ok() {
                tx.ops.extend(extra.ops);
            }
        }
        Ok(())
    }

    /// Convenience: change one element through a closure, as one undo step.
    pub fn edit(
        &mut self,
        id: ElementId,
        label: &str,
        f: impl FnOnce(&mut Element),
    ) -> Result<(), ModelError> {
        let before = self.model.get(id).ok_or(ModelError::NotFound(id))?.clone();
        let mut after = before.clone();
        f(&mut after);
        if after == before {
            return Ok(());
        }
        self.commit(Transaction::new(label).replace(before, after))
    }

    /// Like [`Document::edit`], but merges into the previous undo step when it
    /// edited the same element under the same label. Dragging a value in the
    /// properties panel then undoes in one step, not one per frame.
    pub fn edit_merged(
        &mut self,
        id: ElementId,
        label: &str,
        f: impl FnOnce(&mut Element),
    ) -> Result<(), ModelError> {
        // (walls kept in place by the last edit come after its own op)
        let mergeable = self.redo.is_empty()
            && matches!(self.undo.last(), Some(Step { tx: t, .. }) if t.label == label
                && matches!(t.ops.first(), Some(crate::Op::Replace { after, .. }) if after.id == id)
                && t.ops.iter().all(|o| matches!(o, crate::Op::Replace { .. })));
        if !mergeable {
            return self.edit(id, label, f);
        }
        let current = self.model.get(id).ok_or(ModelError::NotFound(id))?.clone();
        let mut after = current.clone();
        f(&mut after);
        if after == current {
            return Ok(());
        }
        self.commit_merged(Transaction::new(label).replace(current, after))
    }

    /// Commit `tx`, folding it into the last step when that has the same
    /// label and both only replace elements: dragging a value in a field
    /// is then one undo step, even when it changes several elements.
    pub fn commit_merged(&mut self, tx: Transaction) -> Result<(), ModelError> {
        let replaces =
            |t: &Transaction| t.ops.iter().all(|o| matches!(o, crate::Op::Replace { .. }));
        let mergeable = self.redo.is_empty()
            && replaces(&tx)
            && matches!(self.undo.last(), Some(Step { tx: t, .. }) if t.label == tx.label && replaces(t));
        if !mergeable {
            return self.commit(tx);
        }
        if tx.ops.is_empty() {
            return Ok(());
        }
        let mut tx = tx;
        self.apply_settled(&mut tx)?;
        // what followed the edit added or removed elements (insulation
        // round a column, a lintel over a door): a step of its own, or
        // the merge below, which keeps only replaces, would lose them and
        // the history would no longer fit the model
        if !replaces(&tx) {
            self.undo.push(Step::new(tx));
            self.redo.clear();
            return Ok(());
        }
        let step = self.undo.last_mut().expect("a step to merge into");
        // what each element was before the first edit, and is now
        let mut befores: Vec<Element> = vec![];
        for o in step.tx.ops.iter().chain(&tx.ops) {
            if let crate::Op::Replace { before, .. } = o {
                if !befores.iter().any(|b| b.id == before.id) {
                    befores.push(before.clone());
                }
            }
        }
        step.tx.ops = befores
            .into_iter()
            .filter_map(|before| {
                let after = self.model.get(before.id)?.clone();
                (after != before).then_some(crate::Op::Replace { before, after })
            })
            .collect();
        step.id = StepId::next();
        if step.tx.ops.is_empty() {
            self.undo.pop();
        }
        Ok(())
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.tx.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.tx.label.as_str())
    }

    /// Apply `tx` and fold it into the last undo step, as what that edit
    /// brought with it (labels made for what it drew), so undo takes both
    /// back at once. Without a step to fold into, or while there is
    /// something to redo, nothing happens.
    pub fn amend(&mut self, tx: Transaction) -> Result<(), ModelError> {
        if tx.ops.is_empty() || self.undo.is_empty() || !self.redo.is_empty() {
            return Ok(());
        }
        let mut tx = tx;
        self.apply_settled(&mut tx)?;
        let step = self.undo.last_mut().expect("a step to amend");
        step.tx.ops.extend(tx.ops);
        step.id = StepId::next();
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        let Some(step) = self.undo.pop() else {
            return false;
        };
        step.tx
            .inverse()
            .apply(&mut self.model)
            .expect("undoing a committed transaction cannot fail");
        self.redo.push(step);
        true
    }

    /// Take back the last edit for good, without offering it for redo: for
    /// a drag or a keyboard move that was cancelled.
    pub fn discard_last(&mut self) -> bool {
        let Some(tx) = self.undo.pop() else {
            return false;
        };
        tx.tx
            .inverse()
            .apply(&mut self.model)
            .expect("undoing a committed transaction cannot fail");
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        step.tx
            .apply(&mut self.model)
            .expect("redoing an undone transaction cannot fail");
        self.undo.push(step);
        true
    }
}

#[cfg(test)]
mod new_reno {
    use super::*;
    use crate::reno::{Reno, RenoView};
    use crate::{ElementKind, Wall};
    use glam::DVec2;

    /// George 2026-12-02: a wall drawn in an existing-state plan was new
    /// and so vanished from that plan as it was drawn.
    #[test]
    fn what_is_drawn_in_an_existing_state_view_is_existing() {
        let mut doc = Document::from_model(crate::sample::sample_house());
        let lvl = doc.model().levels().next().unwrap().0.id;
        let wall = |x: f64| {
            Element::new(
                "Wall",
                ElementKind::Wall(Wall::new(
                    lvl,
                    DVec2::new(x, 0.0),
                    DVec2::new(x, 3.0),
                    0.3,
                    3.0,
                )),
            )
        };
        let insert = |e: Element| Transaction::new("draw").insert(e);
        doc.set_new_reno(Some(RenoView::Existing));
        let a = wall(0.0);
        let a_id = a.id;
        doc.commit(insert(a)).unwrap();
        assert_eq!(doc.model().get(a_id).unwrap().reno, Some(Reno::Existing));
        doc.set_new_reno(Some(RenoView::New));
        let b = wall(2.0);
        let b_id = b.id;
        doc.commit(insert(b)).unwrap();
        assert_eq!(doc.model().get(b_id).unwrap().reno, None);
    }
}
