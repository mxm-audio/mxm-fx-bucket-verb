//! Presets: what the collection's preset crate needs of this plugin.
//!
//! The format, the library on disk, favourites, the loaded identity, the browser and the host's
//! preset discovery are `mxm-preset`'s. What is left here is what only this plugin knows: its id,
//! its version, its parameters, and its factory set.
//!
//! # The factory set is P6's
//!
//! The brief's twenty-four presets (*Factory presets*: Echoes, Corridors, Rooms, Rings and warble)
//! are chosen by ear at P6 of ops' `plans/plan-mxm-fx-bucket-verb.md`. Until then the plugin has
//! **no `presets/` folder**, which is the kit's own case for a plugin with no factory set:
//! `cargo xtask bundle` checks, stages and installs none, `mxm_preset::read_factory_dir` reads a
//! missing folder as empty, and a host's preset discovery declares no factory location
//! (nice-plug's provider skips a folder that is not there). Init, generated from the defaults, is
//! the browser's one factory entry. P6 adds `presets/` with its `order.txt`.

use std::sync::RwLock;

pub use mxm_preset::{Library, Preset, PresetIdentity, factory};

use crate::params::MxmFxBucketVerbParams;

impl mxm_preset::Instrument for MxmFxBucketVerbParams {
    fn clap_id(&self) -> &'static str {
        crate::CLAP_ID
    }

    /// The plugin's version, its `Plugin::VERSION`: its factory presets are installed for it.
    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    /// In declaration order, from the one list (`MxmFxBucketVerbParams::all_parameters`).
    fn parameters(&self) -> Vec<(&'static str, &dyn mxm_params::ErasedParam)> {
        self.all_parameters()
    }

    fn identity(&self) -> &RwLock<PresetIdentity> {
        &self.preset
    }

    /// The installed set, but in a unit test the repository's, never the machine's.
    #[cfg(test)]
    fn factory_files(&self) -> Vec<(String, String)> {
        FACTORY_FILES
            .iter()
            .map(|(name, json)| ((*name).to_owned(), (*json).to_owned()))
            .collect()
    }
}

/// The factory set as it ships, `(name, json)` in its order: the repository's `presets/`, which
/// is installed for the plugin's version and read there (`mxm_preset::factory_dir`). For the
/// tests and the audits; the plugin itself never reads it. Empty until P6 (the module's docs).
pub static FACTORY_FILES: std::sync::LazyLock<Vec<(&'static str, &'static str)>> =
    std::sync::LazyLock::new(|| {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("presets");
        mxm_preset::read_factory_dir(&folder)
            .into_iter()
            .map(|(file, json)| {
                let name = mxm_preset::Preset::parse(&json, crate::CLAP_ID)
                    .map_or(file, |preset| preset.name);
                (&*String::leak(name), &*String::leak(json))
            })
            .collect()
    });

#[cfg(test)]
mod tests {
    use super::*;
    use mxm_preset::Instrument as _;
    use nice_plug::params::Params as _;

    fn params() -> MxmFxBucketVerbParams {
        MxmFxBucketVerbParams::default()
    }

    /// **The factory set is P6's**: until it lands the browser holds Init alone. P6 changes this to
    /// the brief's twenty-four.
    #[test]
    fn the_factory_bank_is_init_alone_until_p6() {
        assert!(FACTORY_FILES.is_empty(), "the bank arrived: count it here");
        let presets = factory(&params());
        assert_eq!(presets.len(), 1);
        assert_eq!(presets[0].name, mxm_preset::INIT_NAME);
    }

    /// **Init is the parameter defaults**, every parameter written once, under this plugin's id.
    #[test]
    fn init_is_every_parameter_at_its_default() {
        let params = params();
        let init = Preset::init(&params);
        assert_eq!(init.plugin, crate::CLAP_ID);
        assert_eq!(init.params.len(), params.param_map().len());
        for (id, param) in params.parameters() {
            let value = init
                .params
                .get(id)
                .unwrap_or_else(|| panic!("{id} is not in Init"));
            assert_eq!(value.v, param.default_normalised(), "{id}");
        }
        // And it resolves cleanly against the plugin: every id known, nothing missing.
        let (writes, problems) = init.resolve(&params);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(writes.len(), params.param_map().len());
    }

    /// A preset saved from a moved patch reads back where it was set: the format's round trip
    /// through this plugin's own parameters.
    #[test]
    fn a_captured_preset_resolves_to_what_was_set() {
        use nice_plug::params::InternalParamMut;
        let params = params();
        unsafe {
            let _ = params.mix._internal_set_normalized_value(0.8);
            let _ = params.chip._internal_set_normalized_value(0.0);
            let _ = params.b_tap3._internal_set_normalized_value(0.5);
        }
        let json = Preset::capture("Moved", mxm_preset::Category::Template, &params).to_json();
        let read = Preset::parse(&json, crate::CLAP_ID).expect("the file parses");
        let fresh = MxmFxBucketVerbParams::default();
        let (writes, problems) = read.resolve(&fresh);
        assert!(problems.is_empty(), "{problems:?}");
        let at = |id: &str| writes.iter().find(|(w, ..)| *w == id).map(|(.., v)| *v);
        assert_eq!(at("mix"), Some(0.8));
        assert_eq!(at("chip"), Some(0.0));
        assert_eq!(at("b_tap3"), Some(0.5));
    }
}
