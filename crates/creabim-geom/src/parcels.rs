//! The cadastre's parcels in the model, for drawings that name the
//! parcels a line crosses (the long profiles of the connections, George
//! 2026-12-15: "nerozoznáva čísla parciel, cez ktoré prípojka
//! prechádza"). Geom can't read the map's files, so the app and the
//! command line register a provider that reads them
//! ([`creabim_exchange`]'s `kataster::model_parcels`).

use creabim_core::Model;
use glam::DVec2;
use std::sync::OnceLock;

/// The parcels of the map packages in a model: each parcel's number
/// ("199/2") and its boundary in plan, model metres.
pub type Provider = fn(&Model) -> Vec<(String, Vec<DVec2>)>;

static HOOK: OnceLock<Provider> = OnceLock::new();

/// Register the provider; the first call wins.
pub fn set_provider(f: Provider) {
    let _ = HOOK.set(f);
}

/// The parcels the model's map gives; none without a provider or a map.
pub fn of_model(model: &Model) -> Vec<(String, Vec<DVec2>)> {
    HOOK.get().map(|f| f(model)).unwrap_or_default()
}
