//! `mxm-fx-bucket-verb` through MXM Player's own effect chain, against its release bundle.
//!
//! The room stays in `crates/mxm-fx-bucket-verb-dsp`, where its laws are measured
//! (`tests/verification.rs`). These hold the shipping boundary, run through the path a person's
//! audio takes: `mxm-mono-01` into the chain, the reverb after it, the player's worker driven by
//! hand. The reverb is reached, adds nothing before its input and outlives it; **Mix at zero
//! returns the dry to the bit**, set as a host restores a project, by loading a state into the
//! chain's own instance; the player's bypass does too; and once the room has parked on its snap the
//! graph is exact silence. The control map loads as a host reads it and names real parameters.

use mxm_player_harness::harness;

use clack_extensions::state::PluginState;
use harness::{CHANNELS, Harness, HarnessFx};
use mxm_player::events::input::Payload;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

const PLUGIN: &str = "mxm-fx-bucket-verb";
const SOURCE_ID: &str = "dk.mxm.mxm-mono-01";
const EFFECT_ID: &str = "dk.mxm.mxm-fx-bucket-verb";
const BLOCK: usize = 256;
/// The note and its release, the room's calibrated wait after it (about 2.025 × Init's 2 s Decay,
/// plus a lap and the hold), the fade, and room to see the silence after them: eight seconds.
const BLOCKS: usize = 1_500;

/// This plugin's release bundle, or `None` when it has not been built: **the one skip**.
fn bundle() -> Option<PathBuf> {
    let found = mxm_player_harness::host_test::plugin_bundle(PLUGIN).map(|(_, file)| file);
    if found.is_none() {
        eprintln!("skipping: run `cargo xtask bundle {PLUGIN} --release`");
    }
    found
}

/// The source the chain plays, fetched beside the bundle (`test-bundles.txt`). Required once the
/// bundle exists, so a fetch that failed fails the tests rather than passing them unrun.
fn source() -> PathBuf {
    let path = mxm_player_harness::build_dir().join("bundled/mxm-mono-01.clap");
    assert!(
        path.exists(),
        "{} is missing: run `cargo xtask fetch`",
        path.display()
    );
    path
}

/// The nice-plug state a host saves: its length, then uncompressed JSON.
fn decode(bytes: &[u8]) -> Value {
    let size = u64::from_le_bytes(bytes[..8].try_into().expect("CLAP state length prefix"));
    assert_eq!(size as usize, bytes.len() - 8);
    serde_json::from_slice(&bytes[8..]).expect("uncompressed nice-plug state")
}

fn encode(value: &Value) -> Vec<u8> {
    let json = serde_json::to_vec(value).expect("state JSON");
    let mut bytes = Vec::with_capacity(json.len() + 8);
    bytes.extend_from_slice(&(json.len() as u64).to_le_bytes());
    bytes.extend_from_slice(&json);
    bytes
}

/// Sets the effect's Mix to zero as a host restores a project: its own state, saved, changed and
/// loaded back into the instance the chain runs.
fn set_mix_to_zero(fx: &mut HarnessFx) {
    let ext: PluginState = fx
        .instance
        .plugin_shared_handle()
        .get_extension()
        .expect("the effect implements the state extension");
    let mut saved = Vec::new();
    ext.save(&mut fx.instance.plugin_handle(), &mut saved)
        .expect("the state saves");
    let mut state = decode(&saved);
    let params = state["params"].as_object_mut().expect("a parameter map");
    assert!(params.contains_key("mix"), "no `mix` in {params:?}");
    params.insert("mix".into(), json!({"f32": 0.0}));
    let bytes = encode(&state);
    ext.load(&mut fx.instance.plugin_handle(), &mut bytes.as_slice())
        .expect("the state opens");
}

#[derive(Clone, Copy, PartialEq)]
enum Chain {
    /// The source alone.
    Dry,
    /// The reverb after it, at Init.
    Reverb,
    /// The reverb at Mix zero.
    MixZero,
    /// The reverb, switched off by the player.
    Bypassed,
}

fn render(chain: Chain) -> Option<Vec<f32>> {
    let effect = bundle()?;
    let source = source();
    let fx: Vec<(&Path, &str)> = if chain == Chain::Dry {
        vec![]
    } else {
        vec![(effect.as_path(), EFFECT_ID)]
    };
    let mut harness = Harness::with_fx(&source, SOURCE_ID, 1, &fx).expect("the chain builds");
    match chain {
        Chain::MixZero => set_mix_to_zero(harness.fx.first_mut().expect("the effect")),
        Chain::Bypassed => harness.fx[0].bypassed.store(true, Ordering::Relaxed),
        Chain::Dry | Chain::Reverb => {}
    }

    let mut output = Vec::with_capacity(BLOCKS * BLOCK * CHANNELS);
    for block in 0..BLOCKS {
        if block == 2 {
            assert!(harness.push_at(
                0,
                0,
                Payload::NoteOn {
                    channel: 0,
                    key: 60,
                    velocity: 100.0 / 127.0,
                },
            ));
        }
        if block == 28 {
            assert!(harness.push_at(
                0,
                0,
                Payload::NoteOff {
                    channel: 0,
                    key: 60,
                    velocity: 0.0,
                },
            ));
        }
        output.extend_from_slice(harness.render(BLOCK));
    }
    harness.shutdown();
    Some(output)
}

fn peak(interleaved: &[f32]) -> f32 {
    interleaved
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()))
}

fn first_sounding_frame(interleaved: &[f32]) -> Option<usize> {
    interleaved
        .chunks(CHANNELS)
        .position(|frame| frame.iter().any(|sample| *sample != 0.0))
}

fn last_sounding_frame(interleaved: &[f32]) -> Option<usize> {
    interleaved
        .chunks(CHANNELS)
        .enumerate()
        .rev()
        .find(|(_, frame)| frame.iter().any(|sample| *sample != 0.0))
        .map(|(frame, _)| frame)
}

/// **The player hosts it, and what comes back is a room**: finite, audible, nothing before the
/// source sounded, and a tail that outlives it.
#[test]
fn the_reverb_is_reached_and_its_tail_outlives_the_source() {
    let Some(dry) = render(Chain::Dry) else {
        return;
    };
    let wet = render(Chain::Reverb).expect("the bundle existed above");
    assert!(wet.iter().all(|sample| sample.is_finite()));
    assert_ne!(wet, dry, "the loaded effect must change the signal");

    let first = first_sounding_frame(&dry).expect("the source sounded");
    assert!(
        wet[..first * CHANNELS].iter().all(|sample| *sample == 0.0),
        "the effect produced sound before its input"
    );
    let dry_end = last_sounding_frame(&dry).expect("the source sounded");
    let wet_end = last_sounding_frame(&wet).expect("the effect sounded");
    assert!(
        wet_end > dry_end + 24_000,
        "the room ended at {wet_end}, the source at {dry_end}: a two-second room rings past it"
    );
    // The room is heard after the source: its tail half a second on is well over the floor.
    let at = (dry_end + 24_000) * CHANNELS;
    assert!(
        peak(&wet[at..at + 4_800 * CHANNELS]) > 1e-4,
        "the room is silent half a second after the source"
    );
}

/// **Mix at zero returns the dry to the bit**, through the player: the room is Off, the lines
/// empty, and the source passes untouched, sample for sample.
#[test]
fn mix_at_zero_returns_the_dry_to_the_bit() {
    let Some(dry) = render(Chain::Dry) else {
        return;
    };
    let off = render(Chain::MixZero).expect("the bundle existed above");
    // The comparison bites only if the dry is audible: two silences agree for the wrong reason.
    assert!(peak(&dry) > 1e-3, "the source must be audible");
    assert_eq!(off, dry, "Mix at zero must not touch the signal");
}

/// **The player's bypass restores the dry, not silence.**
#[test]
fn player_bypass_restores_the_dry_to_the_bit() {
    let Some(dry) = render(Chain::Dry) else {
        return;
    };
    let bypassed = render(Chain::Bypassed).expect("the bundle existed above");
    assert!(peak(&dry) > 1e-3, "the source must be audible");
    assert_eq!(bypassed, dry);
}

/// **The graph sleeps.** The chips hiss on after the source stops, so the room parks on its
/// calibrated snap, and from there the output is digital silence rather than a floor that keeps a
/// host awake for ever.
#[test]
fn once_the_room_has_parked_the_output_is_exact_silence() {
    let Some(wet) = render(Chain::Reverb) else {
        return;
    };
    let end = BLOCKS * BLOCK;
    let last = last_sounding_frame(&wet).expect("the chain sounded");
    assert!(
        last < end - 4 * BLOCK,
        "the room was still sounding at frame {last} of {end}; the run is too short to prove \
         anything about silence"
    );
    assert!(
        wet[(end - 2 * BLOCK) * CHANNELS..]
            .iter()
            .all(|&s| s == 0.0),
        "the chain must reach exact silence, not a decaying residual"
    );
}

/// The effect's own control map, read through the player's `ControlMap` as a host reads it: Mix,
/// Size and Decay in the roles the classic verb fills, and nothing else claimed.
mod control_map {
    use mxm_player::control_map::ControlMap;
    use mxm_player::control_map::schema;
    use std::path::PathBuf;

    #[test]
    fn mix_size_and_decay_fill_the_reverb_roles_and_nothing_else_is_claimed() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../control-map.json");
        let mut map = ControlMap::shipped();
        map.load_instrument_map(&path)
            .expect("mxm-fx-bucket-verb's map loads");

        let id = super::EFFECT_ID;
        for (role, parameter) in [
            ("fx.reverb", "mix"),
            ("fx.verb_size", "size"),
            ("fx.verb_decay", "decay"),
        ] {
            assert_eq!(
                map.param_for(id, role),
                Some(schema::hash_param_id(parameter)),
                "{role}"
            );
        }
        let standard = schema::shipped();
        let claimed: Vec<_> = standard
            .roles
            .keys()
            .filter_map(|role| map.param_for(id, role))
            .collect();
        assert_eq!(claimed.len(), 3, "{claimed:?}");
    }
}
