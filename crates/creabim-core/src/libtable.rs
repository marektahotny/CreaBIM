//! A table of the program's own items that the element library may add
//! to or correct (KARI meshes, VELOX boards, lintels, steel sections,
//! chimneys): the built-in table, or the library's in its place, read
//! once (the provider is set as the program starts, see
//! `creabim_services::extlib`).

use std::sync::OnceLock;

/// The items in use of one table.
pub struct LibTable<T: 'static> {
    library: OnceLock<fn() -> Option<Vec<T>>>,
    all: OnceLock<&'static [T]>,
}

impl<T: Send + Sync + 'static> LibTable<T> {
    pub const fn new() -> Self {
        Self {
            library: OnceLock::new(),
            all: OnceLock::new(),
        }
    }

    /// Where the library's items come from: the built-in ones with the
    /// library's laid over them, none when the library changes nothing.
    pub fn set_library(&self, f: fn() -> Option<Vec<T>>) {
        let _ = self.library.set(f);
    }

    /// The items in use: the library's, else `built_in`.
    pub fn get(&self, built_in: impl FnOnce() -> &'static [T]) -> &'static [T] {
        self.all
            .get_or_init(|| match self.library.get().and_then(|f| f()) {
                Some(v) if !v.is_empty() => Box::leak(v.into_boxed_slice()),
                _ => built_in(),
            })
    }
}

impl<T: Send + Sync + 'static> Default for LibTable<T> {
    fn default() -> Self {
        Self::new()
    }
}
