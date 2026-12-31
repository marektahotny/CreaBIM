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

/// What takes long goes to a worker from now on (set by the app; without
/// it, in tests, everything is worked out on the spot).
pub fn use_workers(ctx: &eframe::egui::Context) {
    ctx.data_mut(|d| d.insert_temp(eframe::egui::Id::new("workers"), true));
}

/// The window, when work may go to a worker (see [`use_workers`]).
pub fn workers(ctx: &eframe::egui::Context) -> Option<&eframe::egui::Context> {
    let on: Option<bool> = ctx.data(|d| d.get_temp(eframe::egui::Id::new("workers")));
    (on == Some(true)).then_some(ctx)
}

/// A result a worker works out: the last one stands meanwhile, so nothing
/// drawn waits for it.
pub struct Later<K, V> {
    have: Option<(K, V)>,
    coming: Option<std::sync::mpsc::Receiver<(K, V)>>,
}

impl<K, V> Default for Later<K, V> {
    fn default() -> Self {
        Self {
            have: None,
            coming: None,
        }
    }
}

impl<K: Copy + PartialEq + Send + 'static, V: Send + 'static> Later<K, V> {
    /// What the result there now is of.
    pub fn of(&self) -> Option<K> {
        self.have.as_ref().map(|(k, _)| *k)
    }

    /// The result for `key`, or the one before it while `work` runs; none
    /// before the first. Without `workers` (tests) it is worked out here.
    pub fn get<W>(
        &mut self,
        workers: Option<&eframe::egui::Context>,
        key: K,
        work: impl FnOnce() -> W,
    ) -> Option<&V>
    where
        W: FnOnce() -> V + Send + 'static,
    {
        use std::sync::mpsc::{channel, TryRecvError};
        let mut failed = false;
        if let Some(rx) = &self.coming {
            match rx.try_recv() {
                Ok(made) => {
                    self.have = Some(made);
                    self.coming = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.coming = None;
                    failed = true;
                }
            }
        }
        let there = self.have.as_ref().is_some_and(|(k, _)| *k == key);
        if !there && self.coming.is_none() {
            match workers {
                Some(ctx) if !failed => {
                    let (tx, rx) = channel();
                    let (work, ctx) = (work(), ctx.clone());
                    self.coming = Some(rx);
                    std::thread::spawn(move || {
                        creabim_geom::prio::background();
                        let _ = tx.send((key, work()));
                        ctx.request_repaint();
                    });
                }
                _ => self.have = Some((key, work()())),
            }
        }
        self.have.as_ref().map(|(_, v)| v)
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

    #[test]
    fn the_last_result_stands_while_a_worker_makes_the_next() {
        let ctx = eframe::egui::Context::default();
        let mut l = Later::default();
        assert_eq!(l.get(None, 1, || || 10), Some(&10), "on the spot");
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let slow = || {
            move || {
                let _ = wait.recv();
                20
            }
        };
        assert_eq!(l.get(Some(&ctx), 2, slow), Some(&10), "the last one");
        go.send(()).unwrap();
        let t = std::time::Instant::now();
        while l.get(Some(&ctx), 2, || || unreachable!()) != Some(&20) {
            assert!(t.elapsed().as_secs() < 20, "the next one comes");
            std::thread::yield_now();
        }
    }
}
