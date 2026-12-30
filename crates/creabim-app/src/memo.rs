//! What a check or calculation window found, kept until the model, the
//! window's own settings, the language or the application's norm tables
//! change. A window used to redo its whole check on every frame, so the
//! app slowed down while it stayed open (every mouse move is a frame).

use creabim_core::Model;
use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;

/// What the result was worked out from besides the window's own inputs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamp {
    revision: u64,
    lang: crate::i18n::Lang,
    /// The application's norm tables: a new set is a new slice.
    tables: usize,
}

impl Stamp {
    pub fn now(model: &Model) -> Self {
        Stamp {
            revision: model.revision(),
            lang: crate::i18n::lang(),
            tables: creabim_core::fireparams::app_tables().as_ptr() as usize,
        }
    }
}

struct Slot {
    stamp: Stamp,
    key: Box<dyn Any>,
    value: Rc<dyn Any>,
}

/// One remembered result for each window (by name).
#[derive(Default)]
pub struct Memo {
    slots: HashMap<&'static str, Slot>,
    /// While something is dragged, every frame a changed model: results
    /// stay as they were, worked out anew when it is set down.
    pub hold: bool,
}

impl Memo {
    /// `name`'s result for `model` and `key` (the window's settings):
    /// the kept one while nothing it depends on changed, else `work`'s.
    pub fn get<K: PartialEq + 'static, V: 'static>(
        &mut self,
        name: &'static str,
        model: &Model,
        key: K,
        work: impl FnOnce() -> V,
    ) -> Rc<V> {
        let stamp = Stamp::now(model);
        if let Some(s) = self.slots.get(name) {
            if (s.stamp == stamp || self.hold) && s.key.downcast_ref::<K>() == Some(&key) {
                if let Ok(v) = s.value.clone().downcast::<V>() {
                    return v;
                }
            }
        }
        let value = Rc::new(work());
        self.slots.insert(
            name,
            Slot {
                stamp,
                key: Box::new(key),
                value: value.clone(),
            },
        );
        value
    }

    /// Lets `name`'s result go (its window closed).
    pub fn forget(&mut self, name: &'static str) {
        self.slots.remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn worked_out_again_only_on_a_change() {
        let runs = Cell::new(0);
        let work = || {
            runs.set(runs.get() + 1);
            runs.get()
        };
        let mut memo = Memo::default();
        let mut model = Model::new();
        assert_eq!(*memo.get("a", &model, 1u8, work), 1);
        assert_eq!(*memo.get("a", &model, 1u8, work), 1, "kept");
        assert_eq!(*memo.get("a", &model, 2u8, work), 2, "its settings changed");
        model.retain(|_| true);
        assert_eq!(*memo.get("a", &model, 2u8, work), 3, "the model changed");
        assert_eq!(*memo.get("b", &model, 2u8, work), 4, "another window");
        memo.forget("a");
        assert_eq!(*memo.get("a", &model, 2u8, work), 5, "forgotten");
    }
}
