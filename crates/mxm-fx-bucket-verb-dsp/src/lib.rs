//! A reverb made of two bucket brigades, as plain Rust: the room of `mxm-fx-bucket-verb`.
//!
//! Two of mxm-bucket-delay's lines (its `mxm-bucket-delay-dsp`, used as it is), clocked at a locked
//! ratio, each with its six taps, joined through an orthogonal 2×2 matrix and decayed by Jot's rule.
//! The plan is ops' `plans/plan-mxm-fx-bucket-verb.md`; the device is
//! `research:effects/bucket-brigade-delay.md`, the technique `research:effects/feedback-delay-network-reverb.md`.
//!
//! - **The feedback delay network**: Stautner & Puckette, *Designing Multi-Channel Reverberators*,
//!   Computer Music Journal 6(1), 1982 (a unitary matrix times gains below one is stable);
//!   Jot & Chaigne, *Digital Delay Networks for Designing Artificial Reverberators*, AES 90th
//!   Convention, 1991 (each line's gain set from its length so every mode decays at one rate).
//! - **The line**: Holters & Parker, DAFx-18, and Raffel & Smith, DAFx-10, as the delay implements
//!   them.
//! - **The ideas** (two lines at an irrational clock ratio, one inverted return, one Decay and one
//!   Size for both, the tone outside the loop) are from Moritz Klein's video *This analog circuit can
//!   sound like any room* (2026); none of its circuit is used.
//!
//! # The thesis, carried over from the delay
//!
//! Size is the clock. A bigger room is a slower sampler, so it is darker, noisier and grainier, as
//! the chips are; nothing here sets a delay time apart from a clock.
//!
//! # Movement
//!
//! Two of the kit's standard LFOs (`mxm-lfo`) reach the twelve continuous controls off the Lines card
//! through the collection's shared routing (`mxm-modulation`, [`routing`]), each along its knob's own
//! travel ([`travel`]); and the tap motion moves each of the twelve taps' levels to the output on a
//! random sequence of its own (the brief, §12). Neither changes the room's structure.
//!
//! # Diffusion
//!
//! Chip allpasses ([`allpass`]), Schroeder's form around the delay's shortest chip: four in series at
//! each line's input (Diffusion) and one inside each line's loop (Density), each a share blended
//! with the direct path, so each echo arrives as a burst rather than a click (the brief, §13). At
//! zero neither is run, and the room is the one it was without them.

#![forbid(unsafe_code)]

pub mod allpass;
#[cfg(any(test, feature = "conformance"))]
pub mod conformance;
pub mod matrix;
pub mod room;
pub mod routing;
pub mod tilt;
pub mod travel;

pub use matrix::{Sign, matrix};
pub use mxm_bucket_delay_dsp::Line;
pub use mxm_bucket_delay_dsp::bbd::{FilterMode, TAPS};
pub use mxm_lfo::LfoShape;
pub use room::{
    Activity, Controls, LfoControls, LineDelays, LineReading, PHI, Room, SNAP_K, Shape, TAP_RAMP_S,
    TapMotion, delays_in_force,
};
pub use routing::Routing;
pub use travel::Travel;
