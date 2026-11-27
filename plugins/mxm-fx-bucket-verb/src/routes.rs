//! The routing parameters: one presence and one amount per *(target, source)* pair, the brief's §12
//! on the collection's shared routing, in mxm-mono-01's shape, and §13's Diffusion and Density
//! among the targets.
//!
//! The derive needs concrete fields and the room's source list is its own, so the structs are
//! declared here; what is shared is everything around them: `mxm_modulation_params` reads, formats
//! and draws them, and the room (`mxm_fx_bucket_verb_dsp::routing`) sums them.
//!
//! # Permanent ids
//!
//! One `#[nested(id_prefix = …)]` per target, so a pair's ids are `mod_<target>_<source>` and
//! `mod_<target>_<source>on`, mechanically derived and never typed. **Permanent**, like every id in
//! this collection (the owner approved them with the brief's §12, 2026-11-25, and Diffusion's and
//! Density's with §13, 2026-11-26).
//!
//! # An amount is a fraction of the target's whole travel
//!
//! −100…+100 % of its knob's whole travel, in its own curve (the brief, §12), so every row reads
//! as a percent of the control it moves and the DSP's [`FULL_SCALE`] is one. The room smooths an
//! amount as it smooths every control, so the parameter's own smoother is zero-length.

use mxm_fx_bucket_verb_dsp::routing::{
    FULL_SCALE, Routing, SOURCE_NAMES, SOURCES, TARGET_NAMES, TARGETS, offer, target,
};
use mxm_modulation_params::Route;
use mxm_modulation_params::reading::{self, Fader, Reach};
use nice_plug::prelude::*;

/// Every pair's two permanent ids, `(amount, presence)`, in `[target][source]` order.
///
/// **Written out rather than derived at runtime**, as mxm-mono-01 writes its own: a preset's
/// parameter list is `&'static str`, and permanent ids belong in the source where they can be read,
/// grepped and diffed. The `#[nested(id_prefix = …)]` groups in [`Routes`] still produce them; this
/// table names what the derive produces, and `the_id_table_is_what_the_derive_produces` holds the
/// two together.
pub const ROUTE_IDS: [[(&str, &str); SOURCES]; TARGETS] = [
    [
        ("mod_size_lfo1", "mod_size_lfo1on"),
        ("mod_size_lfo2", "mod_size_lfo2on"),
    ],
    [
        ("mod_ratio_lfo1", "mod_ratio_lfo1on"),
        ("mod_ratio_lfo2", "mod_ratio_lfo2on"),
    ],
    [
        ("mod_couple_lfo1", "mod_couple_lfo1on"),
        ("mod_couple_lfo2", "mod_couple_lfo2on"),
    ],
    [
        ("mod_decay_lfo1", "mod_decay_lfo1on"),
        ("mod_decay_lfo2", "mod_decay_lfo2on"),
    ],
    [
        ("mod_diffusion_lfo1", "mod_diffusion_lfo1on"),
        ("mod_diffusion_lfo2", "mod_diffusion_lfo2on"),
    ],
    [
        ("mod_density_lfo1", "mod_density_lfo1on"),
        ("mod_density_lfo2", "mod_density_lfo2on"),
    ],
    [
        ("mod_bias_lfo1", "mod_bias_lfo1on"),
        ("mod_bias_lfo2", "mod_bias_lfo2on"),
    ],
    [
        ("mod_drive_lfo1", "mod_drive_lfo1on"),
        ("mod_drive_lfo2", "mod_drive_lfo2on"),
    ],
    [
        ("mod_tone_lfo1", "mod_tone_lfo1on"),
        ("mod_tone_lfo2", "mod_tone_lfo2on"),
    ],
    [
        ("mod_wobble_lfo1", "mod_wobble_lfo1on"),
        ("mod_wobble_lfo2", "mod_wobble_lfo2on"),
    ],
    [
        ("mod_rate_lfo1", "mod_rate_lfo1on"),
        ("mod_rate_lfo2", "mod_rate_lfo2on"),
    ],
    [
        ("mod_mix_lfo1", "mod_mix_lfo1on"),
        ("mod_mix_lfo2", "mod_mix_lfo2on"),
    ],
];

/// The pair an id belongs to, `(target, source, is_presence)`, or `None` for an id that is not a
/// route's.
pub fn route_of(id: &str) -> Option<(usize, usize, bool)> {
    ROUTE_IDS.iter().enumerate().find_map(|(t, pairs)| {
        pairs
            .iter()
            .enumerate()
            .find_map(|(s, (amount, presence))| {
                if id == *amount {
                    Some((t, s, false))
                } else if id == *presence {
                    Some((t, s, true))
                } else {
                    None
                }
            })
    })
}

/// One target's routes: a presence and a signed amount for each LFO.
///
/// **Presence is the enable and the amount is the depth**, and nothing else: no selector, because a
/// pair *is* its source; no polarity switch, because the amount is signed.
#[derive(Params)]
pub struct TargetRoutes {
    #[id = "lfo1on"]
    pub lfo1_on: BoolParam,
    #[id = "lfo1"]
    pub lfo1: FloatParam,
    #[id = "lfo2on"]
    pub lfo2_on: BoolParam,
    #[id = "lfo2"]
    pub lfo2: FloatParam,
}

/// What every route reads: **a percent of its target's whole travel** (`FULL_SCALE`), signed, never
/// a negative zero (`mxm_modulation_params::reading`).
const REACH: Reach = Reach::new(FULL_SCALE[0][0], reading::PERCENT);

/// A route's amount: signed, centred on zero, and **an amount, so it starts there**, on the travel
/// the pair's offer allows (both halves, every pair here). The room smooths it, so its own smoother
/// is zero-length.
fn amount(target: usize, source: usize) -> FloatParam {
    reading::amount_param(
        reading::amount_name(TARGET_NAMES[target], SOURCE_NAMES[source]),
        REACH,
        Fader::for_offer(offer(target, source), false),
        0.0,
    )
}

/// Whether a route exists: **absent in Init**, every one (the brief, *Init*: no route present).
fn present(target: usize, source: usize) -> BoolParam {
    BoolParam::new(
        reading::presence_name(TARGET_NAMES[target], SOURCE_NAMES[source]),
        false,
    )
}

impl TargetRoutes {
    /// Every pair for one target, absent and at zero depth.
    pub fn new(target: usize) -> Self {
        Self {
            lfo1_on: present(target, 0),
            lfo1: amount(target, 0),
            lfo2_on: present(target, 1),
            lfo2: amount(target, 1),
        }
    }

    /// This target's routes, in source order. **`target` is its index**, for each row's keyboard
    /// scope, its parameters' permanent ids.
    pub fn routes(&self, target: usize) -> [Route<'_>; SOURCES] {
        [0, 1].map(|source| Route {
            source: SOURCE_NAMES[source],
            present: self.presence_param(source),
            amount: self.amount_param(source),
            present_id: ROUTE_IDS[target][source].1,
            amount_id: ROUTE_IDS[target][source].0,
        })
    }

    /// One source's amount, in source order.
    pub fn amount_param(&self, source: usize) -> &FloatParam {
        if source == 0 { &self.lfo1 } else { &self.lfo2 }
    }

    /// One source's presence, in source order.
    pub fn presence_param(&self, source: usize) -> &BoolParam {
        if source == 0 {
            &self.lfo1_on
        } else {
            &self.lfo2_on
        }
    }
}

/// All twelve targets' routes, in the room's target order: the Room card's six, the Chip card's
/// three, the Movement card's three.
#[derive(Params)]
pub struct Routes {
    #[nested(id_prefix = "mod_size", group = "Modulation - Size")]
    pub size: TargetRoutes,
    #[nested(id_prefix = "mod_ratio", group = "Modulation - Ratio")]
    pub ratio: TargetRoutes,
    #[nested(id_prefix = "mod_couple", group = "Modulation - Couple")]
    pub couple: TargetRoutes,
    #[nested(id_prefix = "mod_decay", group = "Modulation - Decay")]
    pub decay: TargetRoutes,
    #[nested(id_prefix = "mod_diffusion", group = "Modulation - Diffusion")]
    pub diffusion: TargetRoutes,
    #[nested(id_prefix = "mod_density", group = "Modulation - Density")]
    pub density: TargetRoutes,
    #[nested(id_prefix = "mod_bias", group = "Modulation - Bias")]
    pub bias: TargetRoutes,
    #[nested(id_prefix = "mod_drive", group = "Modulation - Drive")]
    pub drive: TargetRoutes,
    #[nested(id_prefix = "mod_tone", group = "Modulation - Tone")]
    pub tone: TargetRoutes,
    #[nested(id_prefix = "mod_wobble", group = "Modulation - Wobble")]
    pub wobble: TargetRoutes,
    #[nested(id_prefix = "mod_rate", group = "Modulation - Rate")]
    pub rate: TargetRoutes,
    #[nested(id_prefix = "mod_mix", group = "Modulation - Mix")]
    pub mix: TargetRoutes,
}

impl Default for Routes {
    fn default() -> Self {
        Self::new()
    }
}

impl Routes {
    /// Init: no route present, every depth at zero.
    pub fn new() -> Self {
        Self {
            size: TargetRoutes::new(target::SIZE),
            ratio: TargetRoutes::new(target::RATIO),
            couple: TargetRoutes::new(target::COUPLE),
            decay: TargetRoutes::new(target::DECAY),
            diffusion: TargetRoutes::new(target::DIFFUSION),
            density: TargetRoutes::new(target::DENSITY),
            bias: TargetRoutes::new(target::BIAS),
            drive: TargetRoutes::new(target::DRIVE),
            tone: TargetRoutes::new(target::TONE),
            wobble: TargetRoutes::new(target::WOBBLE),
            rate: TargetRoutes::new(target::RATE),
            mix: TargetRoutes::new(target::MIX),
        }
    }

    /// The twelve targets, in target order.
    pub fn each(&self) -> [&TargetRoutes; TARGETS] {
        [
            &self.size,
            &self.ratio,
            &self.couple,
            &self.decay,
            &self.diffusion,
            &self.density,
            &self.bias,
            &self.drive,
            &self.tone,
            &self.wobble,
            &self.rate,
            &self.mix,
        ]
    }

    /// **The routing as the parameters stand**, for the room: each pair's presence, and its amount
    /// as a plain value, −1…1 of its target's travel. Read once a block; the room smooths.
    pub fn routing(&self) -> Routing {
        let mut routing = Routing::new();
        for (t, group) in self.each().into_iter().enumerate() {
            routing.present[t] = mxm_modulation_params::presences(&group.routes(t));
            for s in 0..SOURCES {
                routing.amounts[t][s] = group.amount_param(s).value();
            }
        }
        routing
    }

    /// Every routing parameter with its permanent id, **in declaration order** (each pair's presence
    /// then its amount), for the preset layer: presets carry routing.
    pub fn parameters(&self) -> Vec<(&'static str, &dyn mxm_params::ErasedParam)> {
        let mut out = Vec::with_capacity(TARGETS * SOURCES * 2);
        for (t, group) in self.each().into_iter().enumerate() {
            for (s, (amount, presence)) in ROUTE_IDS[t].iter().enumerate() {
                out.push((
                    *presence,
                    group.presence_param(s) as &dyn mxm_params::ErasedParam,
                ));
                out.push((
                    *amount,
                    group.amount_param(s) as &dyn mxm_params::ErasedParam,
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mxm_plugin_test::routing_checks;

    /// [`ROUTE_IDS`] names exactly what the derive produces, and nothing else: forty, `mod_` and
    /// the brief's ten targets by two LFOs.
    #[test]
    fn the_id_table_is_what_the_derive_produces() {
        let params = crate::params::MxmFxBucketVerbParams::default();
        let real: std::collections::BTreeSet<String> = params
            .param_map()
            .into_iter()
            .map(|(id, _, _)| id)
            .filter(|id| id.starts_with("mod_"))
            .collect();
        let named: std::collections::BTreeSet<String> = ROUTE_IDS
            .iter()
            .flatten()
            .flat_map(|(amount, presence)| [(*amount).to_owned(), (*presence).to_owned()])
            .collect();
        assert_eq!(named, real, "ROUTE_IDS has drifted from the derived ids");
        assert_eq!(named.len(), TARGETS * SOURCES * 2);
        for (t, pairs) in ROUTE_IDS.iter().enumerate() {
            for (s, (amount, presence)) in pairs.iter().enumerate() {
                assert_eq!(route_of(amount), Some((t, s, false)));
                assert_eq!(route_of(presence), Some((t, s, true)));
            }
        }
        assert_eq!(route_of("mix"), None);
    }

    /// **Every route parameter says what the room does**: the modulation standard's plugin half
    /// (`routing_checks::amounts`), each pair's travel its offer's and every reading surviving the
    /// host's round trip, either side of zero included.
    ///
    /// Falsified before trusted: with the amounts on a 0…1 fader, it names every pair.
    #[test]
    fn every_route_parameter_says_what_the_room_does() {
        let routes = Routes::new();
        let groups = routes.each();
        if let Err(failures) = routing_checks::amounts(
            &mxm_fx_bucket_verb_dsp::conformance::Declared,
            |target, source| Some(groups[target].amount_param(source)),
        ) {
            panic!("{} failure(s):\n{}", failures.len(), failures.join("\n"));
        }
    }

    /// **A route reads a percent of its target's whole travel**, named for the target and its
    /// source, and a reading typed back lands where it came from.
    #[test]
    fn a_route_reads_a_percent_of_its_targets_travel() {
        use mxm_params::ErasedParam;
        let routes = Routes::new();
        assert_eq!(ErasedParam::name(&routes.size.lfo1), "Size from LFO 1");
        assert_eq!(ErasedParam::name(&routes.mix.lfo2_on), "Mix from LFO 2 on");
        for (normalised, text) in [
            (1.0, "+100 %"),
            (0.0, "-100 %"),
            (0.75, "+50 %"),
            (0.5, "+0 %"),
        ] {
            let shown = ErasedParam::format(&routes.decay.lfo2, normalised);
            assert_eq!(shown, text);
            let back = routes
                .decay
                .lfo2
                .string_to_normalized_value(&shown)
                .unwrap();
            assert!((back - normalised).abs() < 1e-4, "{shown} read back {back}");
        }
    }

    /// **Init has no route**, and the routing the room is handed says so.
    #[test]
    fn init_has_no_route() {
        let routing = Routes::new().routing();
        assert_eq!(routing, Routing::new());
    }
}
